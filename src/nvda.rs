use std::path::PathBuf;

type SpeakFn = unsafe extern "system" fn(*const u16) -> i32;
type CancelFn = unsafe extern "system" fn() -> i32;
type RunFn = unsafe extern "system" fn() -> i32;

pub struct Nvda {
    _lib: Option<libloading::Library>,
    speak: Option<SpeakFn>,
    cancel: Option<CancelFn>,
    braille: Option<SpeakFn>,
    running: Option<RunFn>,
    /// Path of the loaded NVDA controller DLL (empty when none was found).
    pub dll: String,
}

impl Nvda {
    pub fn load(custom: &str) -> Nvda {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if !custom.trim().is_empty() {
            candidates.push(PathBuf::from(custom.trim()));
        }
        candidates.push(PathBuf::from("lib/nvdaControllerClient64.dll"));
        candidates.push(PathBuf::from("nvdaControllerClient64.dll"));
        if let Ok(exe) = std::env::current_exe() {
            // Look next to the exe and in the parent folders (target\release -> project folder).
            for anc in exe.ancestors().take(6) {
                candidates.push(anc.join("lib").join("nvdaControllerClient64.dll"));
                candidates.push(anc.join("nvdaControllerClient64.dll"));
            }
        }
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\NVDA\nvdaControllerClient64.dll",
        ));
        candidates.push(PathBuf::from(
            r"C:\Program Files\NVDA\nvdaControllerClient64.dll",
        ));

        // The controller DLL is also built into cwinsole.exe, so a copy of the exe
        // on its own (for example the GitHub release download) still has speech.
        let embedded: &[u8] = include_bytes!("../lib/nvdaControllerClient64.dll");
        for p in candidates {
            if !p.exists() {
                continue;
            }
            if let Some(n) = Self::try_load(&p) {
                return n;
            }
        }
        // Last try: write the built-in DLL to the temp folder and load it from there.
        let tmp = std::env::temp_dir().join("cwinsole").join("nvdaControllerClient64.dll");
        if let Some(d) = tmp.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        if std::fs::write(&tmp, embedded).is_ok() {
            if let Some(n) = Self::try_load(&tmp) {
                return n;
            }
        }
        Nvda {
            _lib: None,
            speak: None,
            cancel: None,
            braille: None,
            running: None,
            dll: String::new(),
        }
    }

    fn try_load(p: &PathBuf) -> Option<Nvda> {
        {
            let lib = match unsafe { libloading::Library::new(p) } {
                Ok(l) => l,
                Err(_) => return None,
            };
            unsafe {
                let speak = lib
                    .get::<SpeakFn>(b"nvdaController_speakText\0")
                    .ok()
                    .map(|s| *s);
                let cancel = lib
                    .get::<CancelFn>(b"nvdaController_cancelSpeech\0")
                    .ok()
                    .map(|s| *s);
                let braille = lib
                    .get::<SpeakFn>(b"nvdaController_brailleMessage\0")
                    .ok()
                    .map(|s| *s);
                let running = lib
                    .get::<RunFn>(b"nvdaController_testIfRunning\0")
                    .ok()
                    .map(|s| *s);
                if speak.is_some() {
                    return Some(Nvda {
                        _lib: Some(lib),
                        speak,
                        cancel,
                        braille,
                        running,
                        dll: p.display().to_string(),
                    });
                }
                None
            }
        }
    }

    pub fn silent() -> Nvda {
        Nvda { _lib: None, speak: None, cancel: None, braille: None, running: None, dll: String::new() }
    }

    pub fn available(&self) -> bool {
        self.speak.is_some()
    }

    /// True when the controller DLL is loaded and NVDA is running.
    pub fn is_running(&self) -> bool {
        match self.running {
            Some(f) => unsafe { f() == 0 },
            None => false,
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub fn speak(&self, s: &str) {
        if s.is_empty() {
            return;
        }
        if let Some(c) = self.cancel {
            unsafe {
                c();
            }
        }
        if let Some(f) = self.speak {
            let w = Self::wide(s);
            unsafe {
                f(w.as_ptr());
            }
        } else {
            println!("[speech] {}", s);
        }
        if let Some(b) = self.braille {
            let w = Self::wide(s);
            unsafe {
                b(w.as_ptr());
            }
        }
    }
}
