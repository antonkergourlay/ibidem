//! The full summary of the open email: the email and its files, nothing else. The older messages
//! quoted under it belong to the summary of the conversation; the window only says that they exist.
//!
//! What the summary leaves out is asked for in a second, short call (see [`super::left_out`]).

use std::sync::atomic::Ordering;

use serde_json::{Map, Value, json};

use super::engine::{self, Answer, Progress, Session, Turn};
use super::exact::as_written;
use super::left_out::{
    added, corrected, left_out, quoted_as_they_are, references, request, without_false_facts,
};
use super::ollama::OllamaError;
use super::open_mail;
use super::person_full::whole_sentences;
use super::sources::Emails;
use super::thread_full::SYSTEM;
use super::tidy::{placed, tidy};
use crate::mcp::sanitize::Hygiene;

const MAIL_TOKENS: u32 = 2000;
pub(super) const LEFT_OUT_TOKENS: u32 = 600;

/// What the model wrote, whole sentences only.
struct Written {
    text: String,
    cut: bool,
    stopped: bool,
}

impl Turn<'_> {
    /// One answer of the model, without tools.
    pub(super) fn write(
        &self,
        messages: &[Value],
        max_tokens: u32,
        on: &mut dyn FnMut(Progress),
    ) -> std::result::Result<engine::Reply, OllamaError> {
        let body = json!({
            "model": self.model,
            "messages": messages,
            "stream": true,
            "think": false,
            "keep_alive": "10m",
            "options": {
                // the same as the chat: another size would load the model again
                "num_ctx": self.limits.num_ctx,
                "num_predict": max_tokens,
                "temperature": 0.2,
            },
        });
        engine::complete(&self.transport, self.cancel, body, on)
    }

    /// The lines that tell what `summary` leaves out of `texts`; `asked` is what the model had.
    /// None rather than an error: the summary stands without them.
    pub(super) fn what_is_left_out(
        &self,
        mut asked: Vec<Value>,
        texts: &[(usize, String)],
        summary: &str,
        references: bool,
    ) -> Vec<String> {
        let left = left_out(texts.iter().map(|(_, t)| t.as_str()).enumerate(), summary);
        if left.is_empty() || self.cancel.load(Ordering::SeqCst) {
            return Vec::new();
        }
        asked.push(json!({ "role": "assistant", "content": summary }));
        asked.push(json!({ "role": "user", "content": request(&left, texts, references) }));
        let lines = match self.write(&asked, LEFT_OUT_TOKENS, &mut |_| {}) {
            Ok(reply) => {
                let text = Hygiene::default().text(&reply.text);
                let stopped = self.cancel.load(Ordering::SeqCst);
                let text = if reply.cut || stopped {
                    whole_sentences(&text)
                } else {
                    &text
                };
                added(text, summary)
            }
            Err(e) => {
                log::warn!("summary: nothing added: {e:?}");
                Vec::new()
            }
        };
        let whole = format!("{summary}\n{}", lines.join("\n"));
        let quotes = quoted_as_they_are(&left, texts, &whole, references);
        [lines, quotes].concat()
    }

    fn piece(
        &self,
        messages: &[Value],
        max_tokens: u32,
        on: &mut dyn FnMut(Progress),
    ) -> std::result::Result<Written, OllamaError> {
        let reply = self.write(messages, max_tokens, on)?;
        let stopped = self.cancel.load(Ordering::SeqCst);
        let text = Hygiene::default().text(&reply.text);
        let text = if reply.cut || stopped {
            whole_sentences(&text)
        } else {
            &text
        };
        Ok(Written {
            text: text.trim().to_string(),
            cut: reply.cut,
            stopped,
        })
    }

    /// Sums up the email `reference`, read as `read_mail` does, which stays in the session.
    pub(super) fn mail_summary(
        &self,
        session: &mut Session,
        question: &str,
        reference: &str,
        on: &mut dyn FnMut(Progress),
    ) -> std::result::Result<Answer, OllamaError> {
        session.ask(question);
        let mut args = Map::new();
        args.insert("mail".into(), json!(reference));
        let mut read = Vec::new();
        let chars = open_mail::summary_chars(self.limits.num_ctx);
        let mail = self.read_mail(session, chars, args, &mut read, on);
        let own = mail.texts.len().saturating_sub(mail.quoted.len());
        let texts = mail.texts.get(..own).unwrap_or_default();
        let files = texts.len() > 1;

        let asked = vec![
            json!({ "role": "system", "content": SYSTEM }),
            json!({ "role": "user", "content": format!(
                "{}\n\n{}",
                mail.email,
                open_mail::summary_request(self.french, files)
            ) }),
        ];
        let first = self.piece(&asked, MAIL_TOKENS, on)?;
        if first.text.is_empty() && !first.stopped {
            return Err(OllamaError::Broken("the model gave no answer".into()));
        }
        let mut stopped = first.stopped;
        // Of a document, only the references: it is summed up, not copied out.
        let alone: Vec<(usize, String)> = texts
            .iter()
            .enumerate()
            .map(|(n, (number, text))| {
                (
                    *number,
                    if n == 0 {
                        text.clone()
                    } else {
                        references(text)
                    },
                )
            })
            .collect();
        let mut more = self.what_is_left_out(asked, &alone, &first.text, files);
        stopped |= self.cancel.load(Ordering::SeqCst);
        let text = corrected(&first.text, &mut more);
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        placed(&mut lines, &mut more);
        let mut text = tidy(lines).join("\n");
        if !more.is_empty() {
            let title = if self.french {
                "À noter aussi"
            } else {
                "Also"
            };
            text.push_str(&format!("\n\n**{title}**\n{}", more.join("\n")));
        }
        let whole: String = texts.iter().map(|(_, text)| format!("{text}\n")).collect();
        text = without_false_facts(&as_written(&text, &whole), &whole, &text);
        if files {
            // Written from this email and its files alone: each line gets the right one.
            let known = Emails::new(texts.iter().map(|(n, text)| (*n, text.as_str())));
            text = known.check_text(&text);
        }

        session.answer(&text);
        Ok(Answer {
            sources: self.sources(session, &text, &read),
            text,
            stopped,
            cut: first.cut,
            partial: mail.partial,
            unread: mail.unread,
            older: !mail.quoted.is_empty(),
        })
    }
}
