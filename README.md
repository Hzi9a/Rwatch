# Rwatch

A terminal system monitor written in Rust, built with [ratatui](https://ratatui.rs). It shows
live CPU, GPU and memory usage, and a searchable process list you can stop processes from.

This is a learning project: it applies a lot of what I picked up while learning Rust and gave me
practice with several new libraries.

## Features

- Live CPU, GPU and memory usage sparklines in one screen.
- Process table with per-process CPU, memory and (where supported) GPU usage, sorted by CPU.
- Search/filter processes by name or PID, and stop them with `SIGTERM` or `SIGKILL`.
- A detailed view with CPU model, per-core usage, GPU vendor/model and memory/swap totals.

## Install

### From source

You need a Rust toolchain (1.85 or newer, edition 2024). Install one with
[rustup](https://rustup.rs) if you don't have it:

```sh
rustup install stable
```

Then install the binary into `~/.cargo/bin`:

```sh
cargo install --path .
```

That puts `rwatch` on your `PATH`. Make sure `~/.cargo/bin` is in your `PATH`.

Or build it without installing:

```sh
git clone https://github.com/Hzi9a/Rwatch
cd Rwatch
cargo build --release
./target/release/rwatch
```

The compiled binary is at `target/release/rwatch` (not `target/build/` — Cargo's output directory
is `target/debug/` for debug builds and `target/release/` for release builds).

### Prebuilt binary

Download the archive for your platform from the
[Releases](https://github.com/Hzi9a/Rwatch/releases) page, extract it, and move the binary
somewhere on your `PATH`:

```sh
tar -xzf rwatch-[version]-x86_64-unknown-linux-gnu.tar.gz
install -m 755 rwatch ~/.local/bin/rwatch
```

## Usage

```sh
rwatch                 # process view (CPU/GPU/memory graphs + process table)
rwatch --cpu           # start on the detailed view, CPU panel only
rwatch --gpu           # start on the detailed view, GPU panel only
rwatch --memory        # start on the detailed view, memory panel only
rwatch -c -g -m        # start on the detailed view with all panels
```

Passthrough flags are combinable; `rwatch --help` lists them all.

### Keys

| Key | Action |
| --- | --- |
| `/` | focus the search box (type to filter live) |
| `Enter` | apply the filter and leave search |
| `Esc` | clear the filter and leave search, or quit when not searching |
| `↑` / `↓`, `k` / `j` | move the process selection |
| `x` | send `SIGTERM` to the selected process |
| `X` | send `SIGKILL` to the selected process |
| `Tab` | switch between the process view and the detailed view |
| `c` / `g` / `m` | toggle panels in the detailed view |
| `q` | quit |

Stopping a process you don't own requires running `rwatch` as root; otherwise the app reports a
permission error in the Help box.

## Notes and limitations

- Built and tested on Linux. `sysinfo` is cross-platform, but other platforms are untested.
- GPU usage needs a backend `sysinfo` can talk to. On Linux that means NVIDIA via NVML; on Intel
  and many AMD systems the GPU panel shows `n/a` and the GPU columns in the process table show
  `—` instead of fabricated numbers.
- Process CPU usage needs two samples, so the first second of the process table shows `0.0%`.
- Process rows are processes, not threads: threads are filtered out on purpose.
