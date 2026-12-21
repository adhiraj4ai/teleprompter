# whisper.cpp for Voice follow, recognised on the presenter's computer

Status: accepted

Voice follow recognises speech with whisper.cpp (through the `whisper-rs` crate) on the
presenter's own computer, with cpal for the microphone. A teleprompter hears unreleased
talks, so nothing may leave the machine, which rules out cloud speech APIs. whisper.cpp
builds from source into the binary (no shared libraries to bundle, unlike Vosk or
sherpa-onnx with ONNX Runtime), runs on macOS and Windows alike, and is accurate with the
small English models. The platform recognisers (Apple's Speech framework, Windows speech)
would avoid the model download but mean two separate integrations and a speech-recognition
permission on top of the microphone.

Whisper isn't a streaming recogniser, so the newest four seconds of audio are recognised
every 0.3 s, silence is skipped, and each round is primed with the Script's upcoming words.
The place in the Script is found by aligning the newest heard words with the Script
(Smith–Waterman), which tolerates misheard and skipped words. The model file is chosen by
the presenter rather than bundled, keeping the app small. Builds without CMake can turn the
`voice` feature off.
