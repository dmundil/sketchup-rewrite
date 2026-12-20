//! `skizze`: führt ein Befehlsskript aus oder liest Befehle Zeile für Zeile.
//!
//!     skizze haus.skz      # Skript ausführen
//!     skizze               # interaktiv: Befehle eintippen, `help` zeigt alle

use std::io::{BufRead, Write};

use kernel::script::{Files, Session};

struct Disk;

impl Files for Disk {
    fn read(&mut self, path: &str) -> Result<String, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(text),
            Err(e) => Err(format!("{} lässt sich nicht lesen: {}", path, e)),
        }
    }

    fn write(&mut self, path: &str, contents: &str) -> Result<(), String> {
        match std::fs::write(path, contents) {
            Ok(()) => Ok(()),
            Err(e) => Err(format!("{} lässt sich nicht schreiben: {}", path, e)),
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut session = Session::new();
    let mut disk = Disk;
    if args.len() > 1 {
        let text = match disk.read(&args[1]) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("{}", e);
                std::process::exit(1);
            }
        };
        match session.run_script(&text, &mut disk) {
            Ok(messages) => {
                for m in messages {
                    println!("{}", m);
                }
            }
            Err(e) => {
                eprintln!("Fehler in {}: {}", args[1], e);
                std::process::exit(1);
            }
        }
        return;
    }

    println!("skizze – 3D-Modellieren mit Drücken/Ziehen. `help` zeigt die Befehle, Strg+D beendet.");
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    let _ = write!(out, "> ");
    let _ = out.flush();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(line) => line,
            Err(_) => break,
        };
        match session.run_line(&line, &mut disk) {
            Ok(Some(message)) => println!("{}", message),
            Ok(None) => {}
            Err(e) => println!("Fehler: {}", e),
        }
        let _ = write!(out, "> ");
        let _ = out.flush();
    }
    println!();
}
