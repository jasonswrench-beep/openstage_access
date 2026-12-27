// SPDX-License-Identifier: Apache-2.0
//! Has the computer's own Word make a .docx of an old .doc file.
//!
//! Word is given a copy in a temporary folder, never the person's file, and runs hidden, with macros off and without
//! asking anything. It is a Word of its own, started here: one that a person is working in is never used, closed or
//! ended. It is kept for the next file and closed after a short rest.

use crate::session::NO_WORD;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{BOOL, GUID, HRESULT, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, DISP_E_EXCEPTION, DISP_E_PARAMNOTFOUND, HWND, LPARAM, RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER};
use windows::Win32::System::Com::{CLSIDFromProgID, CoCreateInstance, CoInitializeEx, IDispatch, CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, DISPATCH_FLAGS, DISPATCH_METHOD, DISPATCH_PROPERTYGET, DISPATCH_PROPERTYPUT, DISPPARAMS, EXCEPINFO};
use windows::Win32::System::Ole::DISPID_PROPERTYPUT;
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::System::Variant::{VARIANT, VT_ERROR};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsWindowVisible};

/// How long Word may take over one file, with starting it.
const LONGEST: Duration = Duration::from_secs(90);
/// How long Word is kept with nothing to do.
const REST: Duration = Duration::from_secs(20);
/// How long to go on asking a Word that says it is busy.
const BUSY: Duration = Duration::from_secs(10);

const NOT_STARTED: &str = "Microsoft Word could not be started to read this old .doc file. Open Word yourself to see if it asks for something, close it, and check the file again.";
const TOO_LONG: &str = "Microsoft Word took too long to read this old .doc file. Open it in Word, save it as .docx, and check that instead.";
const NOT_READ: &str = "Microsoft Word could not read this old .doc file. Open it in Word, save it as .docx, and check that instead.";
const TOO_OLD: &str = "This file comes from a version of Word older than Word 2000, and Word can be set not to open files that old. Save it as .docx in another program that can open it, or ask your computer support, and check that instead.";
const PASSWORD: &str = "This file is protected with a password. Open it in Word, save it as .docx without the password, and check that instead.";
const NO_ROOM: &str = "A temporary copy of this old .doc file could not be made. Check that the computer has free space, and check the file again.";

/// Word's own number for a wrong password (5408).
const WRONG_PASSWORD: HRESULT = HRESULT(0x800A_1520_u32 as i32);

struct Job {
    doc: Vec<u8>,
    answer: Sender<Result<Vec<u8>, String>>,
}

/// The thread that talks to Word. One file at a time.
static WORKER: Mutex<Option<Sender<Job>>> = Mutex::new(None);
/// The process of the Word started here, or 0.
static PROCESS: AtomicU32 = AtomicU32::new(0);
/// Word was given up on and has not come back yet.
static STUCK: AtomicBool = AtomicBool::new(false);

/// Makes a .docx of an old .doc file's contents.
pub fn convert(doc: &[u8]) -> Result<Vec<u8>, String> {
    let mut worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    if STUCK.load(Ordering::SeqCst) {
        return Err(NOT_STARTED.into());
    }
    let (answer, answered) = channel();
    let mut job = Job { doc: doc.to_vec(), answer };
    // The thread is started for the first file, and again if it has ended.
    if let Some(w) = worker.as_ref() {
        match w.send(job) {
            Ok(()) => return wait(&answered),
            Err(back) => job = back.0,
        }
    }
    let (send, jobs) = channel();
    std::thread::Builder::new().name("word".into()).spawn(move || work(&jobs)).map_err(|_| NOT_STARTED)?;
    send.send(job).map_err(|_| NOT_STARTED)?;
    *worker = Some(send);
    wait(&answered)
}

fn wait(answered: &Receiver<Result<Vec<u8>, String>>) -> Result<Vec<u8>, String> {
    match answered.recv_timeout(LONGEST) {
        Ok(done) => done,
        Err(RecvTimeoutError::Disconnected) => Err(NOT_READ.into()),
        Err(RecvTimeoutError::Timeout) => {
            STUCK.store(true, Ordering::SeqCst);
            let started = PROCESS.load(Ordering::SeqCst) != 0;
            end_word();
            // With its Word gone, the thread is free again in a moment.
            let _ = answered.recv_timeout(Duration::from_secs(5));
            Err(if started { TOO_LONG } else { NOT_STARTED }.into())
        }
    }
}

/// Closes the Word started here, when Access is closed.
pub fn finish() {
    // A file is being read: its Word is ended, since nobody is left to wait for it.
    let Ok(mut worker) = WORKER.try_lock() else { return end_word() };
    if worker.take().is_none() {
        return;
    }
    let until = Instant::now() + Duration::from_secs(5);
    while PROCESS.load(Ordering::SeqCst) != 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    end_word();
}

fn work(jobs: &Receiver<Job>) {
    // SAFETY: this thread's own first COM call. The thread keeps COM until it ends.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        return;
    }
    let mut word: Option<Word> = None;
    loop {
        match jobs.recv_timeout(REST) {
            Ok(job) => {
                let done = one(&mut word, &job.doc);
                STUCK.store(false, Ordering::SeqCst);
                let _ = job.answer.send(done);
            }
            Err(RecvTimeoutError::Timeout) => word = None,
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn one(word: &mut Option<Word>, doc: &[u8]) -> Result<Vec<u8>, String> {
    // The Word kept from the last file may have been closed since.
    if word.as_ref().is_some_and(|w| !w.answers()) {
        *word = None;
    }
    let w = match word {
        Some(w) => w,
        None => word.insert(Word::start()?),
    };
    let folder = Folder::new().map_err(|_| NO_ROOM)?;
    let (from, to) = (folder.0.join("file.doc"), folder.0.join("file.docx"));
    std::fs::write(&from, doc).map_err(|_| NO_ROOM)?;
    if let Err(e) = w.save_as_docx(&from, &to) {
        #[cfg(debug_assertions)]
        eprintln!("Word's own reason: {e:?}");
        return Err(why(e.code(), doc).into());
    }
    std::fs::read(&to).map_err(|_| NOT_READ.into())
}

/// What to tell the person when Word refuses a file.
fn why(code: HRESULT, doc: &[u8]) -> &'static str {
    // The file's header comes after the first 512 bytes. Word 6 and 95 begin it with dc a5. Later ones begin it with
    // ec a5, and the length of its list of parts, at 152, tells them apart: 6c in Word 2000, and more after that.
    let number = |at: usize| doc.get(512 + at..514 + at).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let too_old = number(0) == Some(0xa5dc) || number(0) == Some(0xa5ec) && number(152).is_some_and(|n| n < 0x6c);
    match code {
        WRONG_PASSWORD => PASSWORD,
        _ if too_old => TOO_OLD,
        _ => NOT_READ,
    }
}

/// A temporary folder, taken away with what is in it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> std::io::Result<Folder> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let path = std::env::temp_dir().join(format!("openstage-access-{}-{now}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst)));
        std::fs::create_dir(&path)?;
        Ok(Folder(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // Word can hold on to a file for a moment after it is closed.
        for _ in 0..20 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

struct Word(IDispatch);

impl Word {
    fn start() -> Result<Word, String> {
        let name = wide("Word.Application");
        // SAFETY: the name ends in a zero and outlives the call.
        let class = unsafe { CLSIDFromProgID(PCWSTR(name.as_ptr())) }.map_err(|_| NO_WORD)?;
        // SAFETY: COM was started on this thread.
        let app: IDispatch = unsafe { CoCreateInstance(&class, None, CLSCTX_LOCAL_SERVER) }.map_err(|_| NOT_STARTED)?;
        // Word starts a new process for this call. If this one has a file open all the same, it is somebody's.
        if open_files(&app).map_err(|_| NOT_STARTED)? != 0 {
            return Err(NOT_STARTED.into());
        }
        let word = Word(app);
        word.quiet().map_err(|_| NOT_STARTED)?;
        PROCESS.store(word.process().unwrap_or(0), Ordering::SeqCst);
        Ok(word)
    }

    /// Hidden, no questions, no macros. None of these outlast this Word.
    fn quiet(&self) -> windows::core::Result<()> {
        put(&self.0, "Visible", false.into())?;
        put(&self.0, "DisplayAlerts", 0.into())?;
        put(&self.0, "AutomationSecurity", 3.into())
    }

    /// Its process, by the window of an empty document: the only sure way to tell it from another Word.
    fn process(&self) -> Option<u32> {
        let doc = object(&call(&get(&self.0, "Documents").ok()?, "Add", vec![]).ok()?).ok()?;
        let window = get(&doc, "ActiveWindow").and_then(|w| value(&w, "Hwnd")).and_then(|h| i32::try_from(&h));
        let _ = call(&doc, "Close", vec![0.into()]);
        let mut process = 0;
        // SAFETY: a window that is gone gives 0.
        unsafe { GetWindowThreadProcessId(HWND(window.ok()? as isize as *mut _), Some(&mut process)) };
        (process != 0).then_some(process)
    }

    fn answers(&self) -> bool {
        open_files(&self.0).is_ok()
    }

    fn save_as_docx(&self, from: &Path, to: &Path) -> windows::core::Result<()> {
        let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
        // FileName, ConfirmConversions, ReadOnly, AddToRecentFiles, PasswordDocument, PasswordTemplate, Revert,
        // WritePasswordDocument, WritePasswordTemplate, Format, Encoding, Visible, OpenAndRepair, DocumentDirection,
        // NoEncodingDialog. The password is made up, so that a protected file is an error and not a question.
        let open = vec![
            VARIANT::from(&*from), false.into(), true.into(), false.into(), "-".into(), "-".into(), false.into(), "-".into(),
            "-".into(), 0.into(), missing(), false.into(), missing(), missing(), true.into(),
        ];
        let doc = object(&call(&get(&self.0, "Documents")?, "Open", open)?)?;
        // FileName, FileFormat (16 is .docx), LockComments, Password, AddToRecentFiles.
        let saved = call(&doc, "SaveAs2", vec![VARIANT::from(&*to), 16.into(), false.into(), "".into(), false.into()]);
        let closed = call(&doc, "Close", vec![0.into()]);
        saved.and(closed).map(|_| ())
    }
}

impl Drop for Word {
    fn drop(&mut self) {
        // Windows can hand this Word a file that the person opened meanwhile. Then it is theirs, and stays.
        match open_files(&self.0) {
            Ok(0) => drop(call(&self.0, "Quit", vec![0.into()])),
            Ok(_) => {
                let _ = put(&self.0, "DisplayAlerts", (-1).into());
                let _ = put(&self.0, "AutomationSecurity", 1.into());
                let _ = put(&self.0, "Visible", true.into());
            }
            Err(_) => {}
        }
        PROCESS.store(0, Ordering::SeqCst);
    }
}

fn open_files(app: &IDispatch) -> windows::core::Result<i32> {
    get(app, "Documents").and_then(|d| value(&d, "Count")).and_then(|n| i32::try_from(&n))
}

/// Ends the Word started here, unless a person has a file open in it.
fn end_word() {
    let process = PROCESS.swap(0, Ordering::SeqCst);
    if process == 0 || shows_a_file(process) {
        return;
    }
    // SAFETY: the handle is closed once, after its last use.
    unsafe {
        if let Ok(handle) = OpenProcess(PROCESS_TERMINATE, false, process) {
            let _ = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
        }
    }
}

/// Whether one of Word's file windows can be seen in this process.
fn shows_a_file(process: u32) -> bool {
    struct Look {
        process: u32,
        seen: bool,
    }
    unsafe extern "system" fn each(window: HWND, look: LPARAM) -> BOOL {
        // SAFETY: `look` is the `Look` below, which outlives the listing.
        let look = unsafe { &mut *(look.0 as *mut Look) };
        let (mut process, mut class) = (0, [0u16; 32]);
        // SAFETY: both only read the window, and the class name is cut to fit.
        let length = unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            GetClassNameW(window, &mut class)
        };
        if process == look.process && String::from_utf16_lossy(&class[..length.max(0) as usize]) == "OpusApp" && unsafe { IsWindowVisible(window) }.as_bool() {
            look.seen = true;
        }
        true.into()
    }
    let mut look = Look { process, seen: false };
    // SAFETY: `each` runs only during this call.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut look as isize)) };
    look.seen
}

// ---- asking an object by the names of its parts ----

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

/// Stands for an argument that is left out.
fn missing() -> VARIANT {
    let mut v = VARIANT::default();
    // SAFETY: an empty value holds nothing to free, and an error number is plain data.
    unsafe {
        let inner = &mut *v.Anonymous.Anonymous;
        inner.vt = VT_ERROR;
        inner.Anonymous.scode = DISP_E_PARAMNOTFOUND.0;
    }
    v
}

fn object(v: &VARIANT) -> windows::core::Result<IDispatch> {
    IDispatch::try_from(v)
}

fn get(on: &IDispatch, name: &str) -> windows::core::Result<IDispatch> {
    object(&value(on, name)?)
}

fn value(on: &IDispatch, name: &str) -> windows::core::Result<VARIANT> {
    invoke(on, name, DISPATCH_PROPERTYGET, vec![])
}

fn put(on: &IDispatch, name: &str, to: VARIANT) -> windows::core::Result<()> {
    invoke(on, name, DISPATCH_PROPERTYPUT, vec![to]).map(|_| ())
}

fn call(on: &IDispatch, name: &str, args: Vec<VARIANT>) -> windows::core::Result<VARIANT> {
    invoke(on, name, DISPATCH_METHOD, args)
}

/// Calls a part of an object by its name, and asks again while Word says it is busy.
fn invoke(on: &IDispatch, name: &str, how: DISPATCH_FLAGS, mut args: Vec<VARIANT>) -> windows::core::Result<VARIANT> {
    // The last argument goes first.
    args.reverse();
    let until = Instant::now() + BUSY;
    loop {
        match invoke_once(on, name, how, &mut args) {
            Err(e) if [RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER].contains(&e.code()) && Instant::now() < until => std::thread::sleep(Duration::from_millis(100)),
            done => return done,
        }
    }
}

fn invoke_once(on: &IDispatch, name: &str, how: DISPATCH_FLAGS, args: &mut [VARIANT]) -> windows::core::Result<VARIANT> {
    let name = wide(name);
    let mut id = 0;
    // SAFETY: one name, ending in a zero, and room for its one number.
    unsafe { on.GetIDsOfNames(&GUID::zeroed(), &PCWSTR(name.as_ptr()), 1, 0, &mut id)? };
    let mut setting = DISPID_PROPERTYPUT;
    let mut given = DISPPARAMS { rgvarg: args.as_mut_ptr(), cArgs: args.len() as u32, ..Default::default() };
    if how == DISPATCH_PROPERTYPUT {
        given.rgdispidNamedArgs = &mut setting;
        given.cNamedArgs = 1;
    }
    let mut result = VARIANT::default();
    let mut why = EXCEPINFO::default();
    // SAFETY: everything pointed to is above and outlives the call.
    match unsafe { on.Invoke(id, &GUID::zeroed(), 0, how, &given, Some(&mut result), Some(&mut why), None) } {
        // Word's own number says more than "there was an error".
        Err(e) if e.code() == DISP_E_EXCEPTION && why.scode != 0 => Err(HRESULT(why.scode).into()),
        Err(e) => Err(e),
        Ok(()) => Ok(result),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::CLSCTX_INPROC_SERVER;

    /// The same way of asking, tried on an object that every Windows computer has.
    #[test]
    fn parts_are_asked_by_name() {
        let name = wide("Scripting.Dictionary");
        // SAFETY: as in `Word::start`. The object is let go before the thread ends.
        let on: IDispatch = unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            CoCreateInstance(&CLSIDFromProgID(PCWSTR(name.as_ptr())).unwrap(), None, CLSCTX_INPROC_SERVER).unwrap()
        };
        put(&on, "CompareMode", 1.into()).unwrap();
        call(&on, "Add", vec!["Key".into(), 7.into()]).unwrap();
        assert_eq!(value(&on, "Count").and_then(|n| i32::try_from(&n)).unwrap(), 1);
        let item = invoke(&on, "Item", DISPATCH_PROPERTYGET, vec!["KEY".into()]).unwrap();
        assert_eq!(i32::try_from(&item).unwrap(), 7, "the key goes first, and the mode was set");
        // Its own error number comes through: this key is there already.
        assert_eq!(call(&on, "Add", vec!["key".into(), 8.into()]).err().map(|e| e.code()), Some(HRESULT(0x800A_01C9_u32 as i32)));
        assert!(call(&on, "NoSuchPart", vec![missing()]).is_err());
    }

    #[test]
    fn a_refused_file_gets_a_reason() {
        let file = |mark: [u8; 2], parts: u8| {
            let mut f = vec![0; 1024];
            f[512..514].copy_from_slice(&mark);
            f[512 + 152] = parts;
            f
        };
        let refused = HRESULT(0x800A_18A0_u32 as i32);
        assert_eq!(why(refused, &file([0xdc, 0xa5], 0)), TOO_OLD);
        assert_eq!(why(refused, &file([0xec, 0xa5], 0x5d)), TOO_OLD);
        assert_eq!(why(refused, &file([0xec, 0xa5], 0x6c)), NOT_READ);
        assert_eq!(why(refused, b"short"), NOT_READ);
        assert_eq!(why(WRONG_PASSWORD, &file([0xec, 0xa5], 0x5d)), PASSWORD);
    }

    #[test]
    fn a_temporary_folder_goes_away() {
        let folder = Folder::new().unwrap();
        let path = folder.0.clone();
        std::fs::write(path.join("file.doc"), "x").unwrap();
        drop(folder);
        assert!(!path.exists());
    }
}
