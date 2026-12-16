//! Opt-in, on-device microphone dictation for macOS.
//!
//! The recognizer is only started by [`start`]. The request explicitly requires
//! on-device recognition, and this module only reports a transcript. It never
//! submits a command or sends captured audio to a network service.

use std::{
    cell::RefCell,
    ptr::NonNull,
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::Sender,
    },
    thread,
    time::Duration,
};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};
use objc2_avf_audio::{AVAudioEngine, AVAudioInputNode, AVAudioPCMBuffer, AVAudioTime};
use objc2_foundation::{NSError, NSThread};
use objc2_speech::{
    SFSpeechAudioBufferRecognitionRequest, SFSpeechRecognitionResult, SFSpeechRecognitionTask,
    SFSpeechRecognizer, SFSpeechRecognizerAuthorizationStatus,
};

const DICTATION_LIMIT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Listening,
    Transcript(String),
    Stopped,
    Error(String),
}

type Tap = RcBlock<dyn Fn(NonNull<AVAudioPCMBuffer>, NonNull<AVAudioTime>)>;
type Results = RcBlock<dyn Fn(*mut SFSpeechRecognitionResult, *mut NSError)>;

struct Session {
    events: Sender<Event>,
    engine: Retained<AVAudioEngine>,
    input: Retained<AVAudioInputNode>,
    request: Retained<SFSpeechAudioBufferRecognitionRequest>,
    #[allow(dead_code)]
    recognizer: Retained<SFSpeechRecognizer>,
    task: Retained<SFSpeechRecognitionTask>,
    // The framework copies these blocks. Keeping our own strong references
    // also makes their callback lifetime explicit.
    #[allow(dead_code)]
    tap: Tap,
    #[allow(dead_code)]
    results: Results,
}

enum Slot {
    Pending { events: Sender<Event> },
    Active(Session),
}

thread_local! {
    // All AVFoundation state is made, used, and released on the main thread.
    static SLOT: RefCell<Option<Slot>> = const { RefCell::new(None) };
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Requests the two macOS permissions only after an explicit user action.
///
/// `start` must be called on the main thread. A call replaces a prior active
/// session. Any asynchronous permission callback from an older call is ignored.
pub fn start(events: Sender<Event>) {
    if !NSThread::isMainThread_class() {
        let _ = events.send(Event::Error(
            "Dictation must start on the macOS main thread.".into(),
        ));
        return;
    }
    stop_main();
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    SLOT.with(|slot| {
        *slot.borrow_mut() = Some(Slot::Pending {
            events: events.clone(),
        });
    });
    request_speech_permission(generation, events);
}

/// Stops capture and invalidates every pending authorization or recognition callback.
///
/// This function must be called on the main thread.
pub fn stop() {
    if NSThread::isMainThread_class() {
        stop_main();
    }
}

fn request_speech_permission(generation: u64, events: Sender<Event>) {
    let handler = RcBlock::new(move |status| {
        let events = events.clone();
        DispatchQueue::main().exec_async(move || {
            if !current(generation) {
                return;
            }
            if status != SFSpeechRecognizerAuthorizationStatus::Authorized {
                fail(
                    generation,
                    events,
                    "Allow Speech Recognition for openDive in System Settings.",
                );
                return;
            }
            request_microphone_permission(generation, events);
        });
    });
    // The system copies the block before this call returns.
    unsafe { SFSpeechRecognizer::requestAuthorization(&handler) };
}

fn request_microphone_permission(generation: u64, events: Sender<Event>) {
    let callback_events = events.clone();
    let handler = RcBlock::new(move |granted: objc2::runtime::Bool| {
        let events = callback_events.clone();
        DispatchQueue::main().exec_async(move || {
            if !current(generation) {
                return;
            }
            if !granted.as_bool() {
                fail(
                    generation,
                    events,
                    "Allow Microphone access for openDive in System Settings.",
                );
                return;
            }
            begin(generation, events);
        });
    });
    let Some(media_type) = (unsafe { AVMediaTypeAudio }) else {
        fail(
            generation,
            events,
            "macOS did not provide the audio media type.",
        );
        return;
    };
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(media_type, &handler) };
}

fn begin(generation: u64, events: Sender<Event>) {
    if !current(generation) {
        return;
    }
    let recognizer = unsafe { SFSpeechRecognizer::new() };
    if !unsafe { recognizer.supportsOnDeviceRecognition() } || !unsafe { recognizer.isAvailable() }
    {
        fail(
            generation,
            events,
            "On-device dictation is unavailable for this language. Try typing instead.",
        );
        return;
    }

    let engine = unsafe { AVAudioEngine::new() };
    let input = unsafe { engine.inputNode() };
    let format = unsafe { input.outputFormatForBus(0) };
    if unsafe { format.channelCount() == 0 || format.sampleRate() <= 0.0 } {
        fail(
            generation,
            events,
            "No microphone found. Check your sound input.",
        );
        return;
    }

    let request = unsafe { SFSpeechAudioBufferRecognitionRequest::new() };
    unsafe {
        request.setRequiresOnDeviceRecognition(true);
        request.setShouldReportPartialResults(true);
    }
    let request_for_tap = request.clone();
    let tap: Tap = RcBlock::new(
        move |buffer: NonNull<AVAudioPCMBuffer>, _: NonNull<AVAudioTime>| {
            // The tap runs on an audio thread. It only hands the in-memory PCM
            // buffer to Speech and does no allocation, I/O, or event delivery.
            unsafe { request_for_tap.appendAudioPCMBuffer(buffer.as_ref()) };
        },
    );
    unsafe {
        input.installTapOnBus_bufferSize_format_block(
            0,
            1024,
            Some(&format),
            RcBlock::as_ptr(&tap).cast(),
        );
    }

    let events_for_result = events.clone();
    let results: Results = RcBlock::new(
        move |result: *mut SFSpeechRecognitionResult, error: *mut NSError| {
            let (text, final_result) = if let Some(result) = unsafe { result.as_ref() } {
                let text = unsafe { result.bestTranscription().formattedString().to_string() };
                (Some(text), unsafe { result.isFinal() })
            } else {
                (None, false)
            };
            let had_error = !error.is_null();
            let events = events_for_result.clone();
            DispatchQueue::main().exec_async(move || {
                if !current(generation) {
                    return;
                }
                if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
                    let _ = events.send(Event::Transcript(text));
                }
                if had_error {
                    fail(
                        generation,
                        events,
                        "Dictation stopped. Check your microphone and speech settings.",
                    );
                } else if final_result {
                    stop_if_current(generation);
                }
            });
        },
    );
    let task = unsafe { recognizer.recognitionTaskWithRequest_resultHandler(&request, &results) };
    if unsafe { engine.startAndReturnError() }.is_err() {
        unsafe {
            input.removeTapOnBus(0);
            request.endAudio();
            task.cancel();
        }
        fail(generation, events, "Could not start the microphone.");
        return;
    }

    SLOT.with(|slot| {
        if !current(generation) {
            return;
        }
        *slot.borrow_mut() = Some(Slot::Active(Session {
            events: events.clone(),
            engine,
            input,
            request,
            recognizer,
            task,
            tap,
            results,
        }));
    });
    let _ = events.send(Event::Listening);
    schedule_timeout(generation);
}

fn schedule_timeout(generation: u64) {
    thread::spawn(move || {
        thread::sleep(DICTATION_LIMIT);
        DispatchQueue::main().exec_async(move || stop_if_current(generation));
    });
}

fn current(generation: u64) -> bool {
    GENERATION.load(Ordering::SeqCst) == generation
}

fn fail(generation: u64, events: Sender<Event>, message: &str) {
    if !current(generation) {
        return;
    }
    let _ = events.send(Event::Error(message.into()));
    stop_if_current(generation);
}

fn stop_if_current(generation: u64) {
    if current(generation) {
        stop_main();
    }
}

fn stop_main() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let old = SLOT.with(|slot| slot.borrow_mut().take());
    match old {
        Some(Slot::Pending { events }) => {
            let _ = events.send(Event::Stopped);
        }
        Some(Slot::Active(session)) => {
            unsafe {
                session.engine.stop();
                session.input.removeTapOnBus(0);
                session.request.endAudio();
                session.task.cancel();
            }
            let _ = session.events.send(Event::Stopped);
        }
        None => {}
    }
}
