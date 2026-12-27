use std::{
    env,
    process::Command,
    thread,
    time::{Duration, Instant},
};

const HELP: &str = "及时 · 健康提醒
jishi [--water 30] [--stand 45] [--exercise 120] [--terminal] [--test]
依次为喝水、起身、运动的间隔分钟数（0 关闭，最大 1440）。
--terminal  只使用终端
--test      立即测试一次并退出
Ctrl+C      停止提醒";
const MESSAGES: [&str; 3] = [
    "喝几口水，补充水分。",
    "起身走一走，放松肩颈。",
    "安排几分钟运动，试试快走或伸展。",
];

struct Timer {
    message: &'static str,
    interval: Duration,
    next: Duration,
}
fn schedule(minutes: [u32; 3]) -> Vec<Timer> {
    minutes
        .into_iter()
        .zip(MESSAGES)
        .filter(|(m, _)| *m > 0)
        .map(|(m, message)| {
            let interval = Duration::from_secs(u64::from(m) * 60);
            Timer {
                message,
                interval,
                next: interval,
            }
        })
        .collect()
}
fn due(timers: &mut [Timer], now: Duration) -> String {
    let mut messages = Vec::new();
    for t in timers {
        if now >= t.next {
            messages.push(t.message);
            // Skip missed cycles while keeping all timers on the original grid.
            let cycles = now.as_secs() / t.interval.as_secs() + 1;
            t.next = Duration::from_secs(cycles * t.interval.as_secs());
        }
    }
    messages.join(" ")
}
fn notify(message: &str, terminal: bool) {
    println!("\x07及时 · {message}");
    if terminal {
        return;
    }
    #[cfg(target_os = "macos")]
    let result = Command::new("osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display notification (item 1 of argv) with title \"及时\"",
            "-e",
            "end run",
            message,
        ])
        .status();
    #[cfg(windows)]
    let result = Command::new("powershell.exe")
        .env("JISHI_MESSAGE", message)
        .args([
            "-NoProfile",
            "-Command",
            "$null=(New-Object -ComObject WScript.Shell).Popup($env:JISHI_MESSAGE, 10, '及时', 64)",
        ])
        .status();
    #[cfg(not(any(windows, target_os = "macos")))]
    let result = Command::new("notify-send").args(["及时", message]).status();
    if !result.is_ok_and(|s| s.success()) {
        eprintln!("桌面通知发送失败，请检查通知服务或使用 --terminal。");
    }
}
fn run() -> Result<(), String> {
    let mut minutes = [30, 45, 120];
    let mut terminal = false;
    let mut test = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let index = match arg.as_str() {
            "--water" => 0,
            "--stand" => 1,
            "--exercise" => 2,
            "--terminal" => {
                terminal = true;
                continue;
            }
            "--test" => {
                test = true;
                continue;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            _ => return Err(format!("未知选项 {arg}")),
        };
        minutes[index] = args
            .next()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|m| *m <= 1440)
            .ok_or_else(|| format!("{arg} 需要 0 到 1440 的整数"))?;
    }
    let mut timers = schedule(minutes);
    if timers.is_empty() {
        return Err("至少开启一项提醒".into());
    }
    if test {
        notify(
            &timers
                .iter()
                .map(|t| t.message)
                .collect::<Vec<_>>()
                .join(" "),
            terminal,
        );
        return Ok(());
    }
    println!("及时已启动，按 Ctrl+C 退出。");
    for t in &timers {
        println!("每 {} 分钟 · {}", t.interval.as_secs() / 60, t.message)
    }
    let start = Instant::now();
    loop {
        let next = timers.iter().map(|t| t.next).min().unwrap();
        thread::sleep(next.saturating_sub(start.elapsed()));
        let message = due(&mut timers, start.elapsed());
        if !message.is_empty() {
            notify(&message, terminal)
        }
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}\n{HELP}");
        std::process::exit(2)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent() {
        let mut t = schedule([30, 45, 120]);
        assert!(due(&mut t, Duration::from_secs(1799)).is_empty());
        assert_eq!(due(&mut t, Duration::from_secs(1800)), MESSAGES[0]);
        assert_eq!(due(&mut t, Duration::from_secs(2700)), MESSAGES[1]);
    }
    #[test]
    fn combine_and_skip() {
        let mut t = schedule([1, 2, 3]);
        assert_eq!(due(&mut t, Duration::from_secs(361)), MESSAGES.join(" "));
        assert!(due(&mut t, Duration::from_secs(362)).is_empty());
        assert_eq!(due(&mut t, Duration::from_secs(420)), MESSAGES[0]);
    }
    #[test]
    fn disabled() {
        let mut t = schedule([0, 0, 1]);
        assert_eq!(due(&mut t, Duration::from_secs(60)), MESSAGES[2]);
    }
}
