//! Interactive read-eval-print loop.
//!
//! Each line is parsed, checked and executed in a persistent interpreter,
//! so global variables and functions survive between inputs. A line that
//! ends with `:` starts a multi-line block; the block is submitted on the
//! first empty line. Errors are printed and never end the session. The
//! session ends on `exit`, Ctrl-D or an unrecoverable input error.

use std::io::Write;

use rustyline::error::ReadlineError;
use rustyline::DefaultEditor;

use crate::eval_in;
use crate::interp::Interpreter;

/// Primary prompt shown while waiting for a fresh input.
const PROMPT: &str = "nova> ";
/// Continuation prompt shown while collecting a multi-line block.
const CONTINUATION_PROMPT: &str = "...> ";

/// Runs the REPL until the user exits.
pub fn run() -> Result<(), String> {
    let mut editor = DefaultEditor::new().map_err(|err| err.to_string())?;
    let mut interpreter = Interpreter::new();
    let mut buffer = String::new();
    let mut collecting = false;

    // A one-line hint on start-up: without it there is no visible way to
    // learn that `exit` leaves the session. Printed to stderr so that a
    // piped session only sees program output on stdout.
    eprintln!("Nova REPL — type `exit` or press Ctrl-D to quit.");

    loop {
        let prompt = if collecting {
            CONTINUATION_PROMPT
        } else {
            PROMPT
        };
        match editor.readline(prompt) {
            Ok(line) => {
                if !collecting && line.trim() == "exit" {
                    break;
                }
                let _ = editor.add_history_entry(line.as_str());

                if collecting && line.trim().is_empty() {
                    collecting = false;
                    let source = std::mem::take(&mut buffer);
                    evaluate(&mut interpreter, &source);
                    continue;
                }

                buffer.push_str(&line);
                buffer.push('\n');

                if !collecting {
                    if line.trim_end().ends_with(':') {
                        collecting = true;
                    } else {
                        let source = std::mem::take(&mut buffer);
                        evaluate(&mut interpreter, &source);
                    }
                }
            }
            Err(ReadlineError::Interrupted) => {
                // Ctrl-C drops the pending input and keeps the session.
                buffer.clear();
                collecting = false;
            }
            Err(ReadlineError::Eof) => break,
            Err(err) => return Err(err.to_string()),
        }
    }

    Ok(())
}

/// Evaluates one chunk of input, printing any errors to stderr.
fn evaluate(interpreter: &mut Interpreter, source: &str) {
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    if let Err(errors) = eval_in(interpreter, source, &mut out) {
        let _ = out.flush();
        for err in errors {
            eprintln!("{err}");
        }
    }
    let _ = out.flush();
}
