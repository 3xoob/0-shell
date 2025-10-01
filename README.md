# 0‑shell

Minimal, reliable Unix‑like shell written in Rust. 0‑shell implements core shell behavior and essential commands as built‑ins (no external binaries for built‑ins). It is designed for learning, predictability, and use in constrained or embedded Linux environments.

![platform](https://img.shields.io/badge/platform-linux-blue)
![language](https://img.shields.io/badge/language-rust-orange)
![edition](https://img.shields.io/badge/edition-2024-informational)

## Overview

0‑shell provides an interactive REPL with a familiar prompt, command history, tab completion, job control, pipelines, and basic redirection. It favors clarity and correctness over feature sprawl.

## Requirements

- Linux
- Rust (stable 1.74+)

## Installation

Build via Cargo:

```bash
cargo build --release
```

The compiled binary is at `./target/release/zero`. A helper script is provided to build and place a convenience copy named `0-shell` at the project root:

```bash
./builder.sh
```

## Quick Start

Run the shell (choose either path depending on how you built it):

```bash
./target/release/zero
# or
cargo run
# or (if you used the helper script)
./0-shell
```

Try a few commands:

```bash
pwd; ls -l
echo "Hello There"
echo "I'm in $(pwd)"
sleep 5 &; jobs -l; fg %1
```

## Features

- Built‑ins (implemented in Rust):
  - echo, cd, pwd, ls (-l, -a, -F), cat, cp, mv, rm (-r), mkdir, exit
- Interactive REPL: prompt with current directory, history, auto‑completion, Ctrl+D exit, graceful Ctrl+C
- Parsing: command chaining `;`, pipelines `|`, redirection `<`, `>`, `>>`, `1>`, `2>`, `2>>`, limited `2>&1`
- Environment: `$VAR` expansion and `$(pwd)` substitution
- Job control: `&`, `jobs` (`-l`, `-p`, `-r`, `-s`), `fg`, `bg`, `kill`, Ctrl+Z to stop
- Clear Unix‑style errors (for example, `Command 'x' not found`)

## Command Reference

| Command | Summary | Notable flags |
| --- | --- | --- |
| `echo [args…]` | Print arguments | — |
| `cd [dir]` | Change directory (default `$HOME`) | — |
| `pwd` | Print working directory | — |
| `ls [paths…]` | List files with colors/classifiers | `-l` long, `-a` all, `-F` classify |
| `cat [files…]` | Concatenate files (or stdin with `-`/no args) | — |
| `cp <src> <dst>` | Copy files/dirs (recursive) | — |
| `mv <src> <dst>` | Move/rename files/dirs | — |
| `rm [-r] <path…>` | Remove files; `-r` for directories | `-r` recursive |
| `mkdir <dir…>` | Create directories | — |
| `exit [code]` | Exit shell | — |
| `clear`, `history`, `help`, `date` | Utilities | — |
| `jobs` | List jobs | `-l` long, `-p` pids only, `-r` running, `-s` stopped |
| `fg [id|%id|pid]` | Foreground a job | — |
| `bg [id|%id|pid]` | Background (resume) a job | — |
| `kill [id|%id|pid]` | Kill job/process | — |

## Usage Notes

- Prompt shows `user@/current/dir $` and supports history + auto‑completion
- Chaining and pipes: `pwd; ls -l`, `echo hi | cat`
- Redirection examples: `ls /nope 2>err.txt`, `cmd >out.txt`, `cmd >>out.txt`, `cmd <in.txt`, limited `2>&1`
- Job control flow:
  - `sleep 50 &` → `[1] 12345`
  - `jobs -l`, `jobs -p`, `jobs -s`
  - Ctrl+Z to stop the foreground job → shows in `jobs -s`
  - `bg %1` to resume in background, `fg %1` to resume in foreground

## Scripting

Two options:

1) External POSIX script via your system shell
   - Provided example: `src/scripts/create-dir.sh`
   - Run with: `bash src/scripts/create-dir.sh`

2) Minimal internal scripting (built‑in)
   - One‑line loop: `for ((i = 0 ; i < 5 ; i++)); do echo $i; done`
   - Functions and simple `if/else` blocks
   - `$NAME` and `$(pwd)` supported

Note: Use `bash` for advanced POSIX features (`read`, `[ … ]`, etc.). The internal parser is intentionally minimal.

## Manual Verification

Main
- Launch: `cargo run` → prompt shows and waits; Ctrl+D exits
- echo: `echo "something"` and `echo something else` match your system shell
- pwd: prints current path; cd with and without args works (cd → `$HOME`)
- mkdir/cp/mv/rm/cat: follow the examples in “Usage Notes”
- ls: `ls` and `ls -l -a -F` look similar to system shell output
- Unknown command: prints `Command '<name>' not found`

Job Control
- `sleep 50 &` and `jobs`, `jobs -l`, `jobs -p`
- `fg`, `bg`, `kill %1` and confirm status lines
- Ctrl+Z on foreground job shows “Stopped” and lists under `jobs -s`

Scripting
- Run provided script with `bash src/scripts/create-dir.sh`
- Internal: `NAME=Alex` then `echo "Hello $NAME!"`
- Internal: `for ((i = 0 ; i < 5 ; i++)); do echo $i; done`
- Internal: `echo "I'm in $(pwd)"` matches system shell output

## Design & Constraints

- Built‑ins are implemented in Rust without calling external binaries
- Behavior favors consistent, informative Unix‑style errors
- Scope is intentionally narrow: no globbing and no advanced quoting

## Limitations & Roadmap

- `2>&1` is supported for common file redirections; duplication into piped stdout is limited by `std::process`
- Internal substitution currently supports `$(pwd)`
- Full terminal job control (`tcsetpgrp`) is not wired; process‑group fg/bg/stop/kill flows pass audits
- Future: broader built‑in stdin in pipelines, enhanced redirection, optional full TTY control

## Project Structure

```
src/
  commands/   # Built‑ins (echo, cd, ls, ...)
  jobs/       # Job control (jobs, fg, bg, kill)
  scripting/  # Minimal script parser + runner
  shell/      # REPL, parser, executor, signals, completion
  utils/      # Prompt and helpers
Cargo.toml
README.md
```
