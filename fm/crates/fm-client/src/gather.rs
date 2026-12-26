//! From the edits a person makes to the commands that go out. Marks and notes are gathered until the beat, so that many become one command; what the
//! person did in between keeps its place: a command never overtakes the edits made before it.
use crate::device::Device;
use fm_domain::{limits::MAX_MARKS, Body, Command, CommandId};
use fm_protocol::MAX_COMMANDS;

impl Device {
    /// Puts a command in line, behind the marks and notes made before it: it may end the right to them, or be about them.
    pub(crate) fn line_up(&mut self, body: Body) -> CommandId {
        while let Some(edits) = self.gathered() {
            self.out.queue.push(edits);
        }
        let cid = self.next_cid();
        self.out.queue.push(Command { cid: cid.clone(), body });
        cid
    }

    /// What goes out with this beat: the waiting commands in order, then what was gathered since the last of them. What does not fit into one frame
    /// waits for the next beat.
    pub(crate) fn gather(&mut self) -> Vec<Command> {
        let take = self.out.queue.len().min(MAX_COMMANDS);
        let mut commands: Vec<Command> = self.out.queue.drain(..take).collect();
        while commands.len() < MAX_COMMANDS {
            let Some(edits) = self.gathered() else { break };
            commands.push(edits);
        }
        commands
    }

    /// Takes the next command out of the gathered edits: marks (per sheet, in batches the protocol allows), then notes.
    fn gathered(&mut self) -> Option<Command> {
        let body = if let Some(mut sheet) = self.out.marks.first_entry() {
            let blatt = sheet.key().clone();
            let marks = sheet.get_mut();
            let keys: Vec<_> = marks.keys().take(MAX_MARKS).cloned().collect();
            let batch = keys.iter().filter_map(|k| marks.remove(k)).collect();
            if marks.is_empty() {
                sheet.remove();
            }
            Body::Marks { blatt, marks: batch }
        } else {
            let (_, note) = self.out.notes.pop_first()?;
            Body::Note { note }
        };
        Some(Command { cid: self.next_cid(), body })
    }

    pub(crate) fn next_cid(&mut self) -> CommandId {
        self.out.next_cid += 1;
        CommandId::new(format!("{}-{}", self.node, self.out.next_cid))
    }
}
