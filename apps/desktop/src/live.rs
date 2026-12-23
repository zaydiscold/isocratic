//! The private door for agents: a socket in the person's own folder that exists only while the
//! person has it open. It carries five fixed questions to the page and brings the answers back.
//! Nothing here can run a script, open a path or accept a suggestion.
use serde_json::{json, Value};
use std::{
    collections::VecDeque, fs, io::{self, Read, Write}, os::fd::AsRawFd, os::unix::{fs::{DirBuilderExt, PermissionsExt}, net::{UnixListener, UnixStream}},
    path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicUsize, Ordering}, Arc, Mutex}, time::{Duration, Instant},
};

const QUESTIONS: [&str; 5] = ["status", "show", "look", "propose", "proposal"];
/// Longest question, how many of them in a second, how long one may take to arrive, how many
/// programs at once.
const LONGEST: usize = 1 << 20;
const A_SECOND: usize = 20;
const PATIENCE: Duration = Duration::from_secs(5);
const GUESTS: usize = 4;

/// Asks the page and waits for its answer.
type Ask = dyn Fn(Value) -> Result<Value, String> + Send + Sync;

pub struct Live {
    path: PathBuf,
    shut: Arc<AtomicBool>,
}

/// Where the sockets of all windows lie.
pub fn folder() -> Option<PathBuf> {
    std::env::var_os("ISOCRATIC_LIVE").map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".isocratic/live")))
}

extern "C" {
    fn geteuid() -> u32;
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    fn getpeereid(socket: i32, user: *mut u32, group: *mut u32) -> i32;
    #[cfg(target_os = "linux")]
    fn getsockopt(socket: i32, level: i32, name: i32, value: *mut std::ffi::c_void, length: *mut u32) -> i32;
}

/// Whether the program at the other end runs as this very user. When in doubt, no.
fn same_person(s: &UnixStream) -> bool {
    #[cfg(any(target_os = "macos", target_os = "ios", target_os = "freebsd"))]
    {
        let (mut user, mut group) = (u32::MAX, u32::MAX);
        // Safety: the socket is open for as long as `s` lives, and both places to write to are ours.
        unsafe { getpeereid(s.as_raw_fd(), &mut user, &mut group) == 0 && user == geteuid() }
    }
    #[cfg(target_os = "linux")]
    {
        // Process, user and group, as the kernel wrote them down when the line was opened.
        let (mut who, mut length) = ([0u32, u32::MAX, u32::MAX], 12u32);
        // Safety: SOL_SOCKET is 1, SO_PEERCRED is 17, and the kernel writes at most `length` bytes.
        unsafe { getsockopt(s.as_raw_fd(), 1, 17, who.as_mut_ptr().cast(), &mut length) == 0 && length == 12 && who[1] == geteuid() }
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "freebsd", target_os = "linux")))]
    {
        let _ = s;
        false
    }
}

impl Live {
    /// Opens the door in `folder`. Only this user can enter the folder, and only this user can use
    /// the socket in it.
    pub fn open(folder: &Path, ask: Arc<Ask>) -> io::Result<Live> {
        fs::DirBuilder::new().recursive(true).mode(0o700).create(folder)?;
        if !fs::symlink_metadata(folder)?.is_dir() {
            return Err(io::Error::other("the folder for agents is a link to somewhere else"));
        }
        // Fails when the folder belongs to somebody else, which is what we want.
        fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        for e in fs::read_dir(folder)?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "sock")) {
            // Left behind by a crash: nobody listens there any more.
            if UnixStream::connect(e.path()).is_err() {
                let _ = fs::remove_file(e.path());
            }
        }
        let path = folder.join(format!("{}.sock", std::process::id()));
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
        let shut = Arc::new(AtomicBool::new(false));
        let (closed, inside, recent) = (shut.clone(), Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(VecDeque::new())));
        std::thread::spawn(move || {
            for line in listener.incoming() {
                if closed.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(line) = line else {
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                };
                if !same_person(&line) {
                    continue;
                }
                if inside.fetch_add(1, Ordering::SeqCst) >= GUESTS {
                    inside.fetch_sub(1, Ordering::SeqCst);
                    let _ = line.set_write_timeout(Some(Duration::from_millis(200)));
                    say(&line, &Err("too many programs are talking to this window".into()));
                    continue;
                }
                let (closed, inside, recent, ask) = (closed.clone(), inside.clone(), recent.clone(), ask.clone());
                std::thread::spawn(move || {
                    serve(&line, &closed, &recent, &*ask);
                    inside.fetch_sub(1, Ordering::SeqCst);
                });
            }
        });
        Ok(Live { path, shut })
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        // Wakes the thread that waits for the next program, so that it sees the door is shut.
        let _ = UnixStream::connect(&self.path);
        let _ = fs::remove_file(&self.path);
    }
}

fn say(mut line: &UnixStream, answer: &Result<Value, String>) -> bool {
    let text = match answer {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "error": e }),
    };
    line.write_all(format!("{text}\n").as_bytes()).is_ok()
}

/// Answers one program until it hangs up, is too slow or says something endless.
fn serve(mut line: &UnixStream, shut: &AtomicBool, recent: &Mutex<VecDeque<Instant>>, ask: &Ask) {
    let _ = line.set_write_timeout(Some(PATIENCE));
    let (mut held, mut part) = (Vec::new(), [0u8; 8192]);
    let mut since = Instant::now();
    loop {
        if let Some(end) = held.iter().position(|b| *b == b'\n') {
            let rest = held.split_off(end + 1);
            let answer = if shut.load(Ordering::SeqCst) { Err("the person has shut agents out".into()) } else if too_fast(recent) { Err(format!("too many questions. At most {A_SECOND} in a second")) } else { question(&held).and_then(ask) };
            if !say(line, &answer) {
                return;
            }
            (held, since) = (rest, Instant::now());
            continue;
        }
        if held.len() > LONGEST {
            say(line, &Err("this question is longer than 1 MB".into()));
            return;
        }
        let Some(left) = PATIENCE.checked_sub(since.elapsed()).filter(|l| !l.is_zero()) else { return };
        let _ = line.set_read_timeout(Some(left));
        match line.read(&mut part) {
            Ok(0) | Err(_) => return,
            Ok(n) => held.extend_from_slice(&part[..n]),
        }
    }
}

fn too_fast(recent: &Mutex<VecDeque<Instant>>) -> bool {
    let Ok(mut r) = recent.lock() else { return true };
    while r.front().is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
        r.pop_front();
    }
    if r.len() >= A_SECOND {
        return true;
    }
    r.push_back(Instant::now());
    false
}

/// Takes in one line and passes on only what we know.
fn question(line: &[u8]) -> Result<Value, String> {
    let q: Value = serde_json::from_slice(line).map_err(|_| "this is not a question in JSON")?;
    let ask = q["ask"].as_str().filter(|a| QUESTIONS.contains(a)).ok_or_else(|| format!("a question is {}", QUESTIONS.join(", ")))?;
    let args = match &q["args"] {
        Value::Null => json!({}),
        a if a.is_object() => a.clone(),
        _ => return Err("args must be an object".into()),
    };
    let short = |k: &str| q["agent"][k].as_str().unwrap_or("").chars().filter(|c| !c.is_control()).take(60).collect::<String>();
    Ok(json!({ "ask": ask, "args": args, "agent": { "name": short("name"), "version": short("version") } }))
}
