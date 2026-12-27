# 及时

一个离线运行的 Rust 命令行工具。默认每 30 分钟提醒喝水，每 45 分钟提醒起身，每 120 分钟提醒运动。久坐提醒从启动时开始计时，不检测坐姿或键盘活动。

## 快速开始

安装稳定版 Rust（支持 2024 edition），在项目目录运行以下命令。

```sh
cargo run --release -- --test
cargo run --release
```

保持程序运行，按 Ctrl+C 停止。重新启动会重新计时。多项提醒同时到期会合并显示，程序延迟时每项最多补发一次。

## 自定义

运行以下命令将喝水间隔改为 20 分钟，起身间隔改为 50 分钟，关闭运动提醒。

```sh
cargo run --release -- --water 20 --stand 50 --exercise 0
```

每项可设为 0 到 1440 的整数，至少保留一项。参数只对本次运行有效。使用 `--help` 查看选项。

## 通知

- Linux 桌面需要通知服务和 `notify-send`，Ubuntu 可安装 libnotify-bin。
- macOS 使用 osascript，请允许系统通知。
- Windows 使用 Windows PowerShell 弹窗，10 秒后自动关闭。
- 终端始终显示提醒并发送响铃字符。实际声音取决于终端设置。使用 `--terminal` 可关闭桌面通知。

## 开发

`cargo test` 运行计时测试。项目仅使用 Rust 标准库。
