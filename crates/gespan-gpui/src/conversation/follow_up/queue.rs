//! Putting a whole message on the queue, as it was meant to be sent.
use super::*;

impl Conversation {
    /// Queues `message` as it is: its prepared prompt, files and mode go with
    /// it, so nothing is rebuilt from its text when it is sent later.
    pub(in crate::conversation) fn enqueue_message(
        &mut self,
        mut message: Message,
        invert: bool,
        cx: &mut Context<Self>,
    ) {
        message.steer = message.can_steer()
            && self.steers_follow_up(invert, cx)
            // Held messages wait for Resume instead of joining a settling turn.
            && !crate::hold::active(cx)
            && !self.app_message_held_back(&message, cx);
        if invert && self.busy && message.steer {
            self.follow_ups.requested = Some(message.id.clone());
        }
        self.follow_ups.motion.insert(
            &message.id,
            self.follow_ups.state.messages.is_empty(),
            !cx.reduce_motion(),
        );
        self.follow_ups.state.messages.push(message);
        self.save_follow_ups(cx);
    }
    /// A launch that can't start now (held, or a stop is settling) waits on
    /// the queue whole. While stopping it goes next, as a continuation.
    pub(in crate::conversation) fn queue_launch(
        &mut self,
        message: Message,
        cx: &mut Context<Self>,
    ) {
        let id = message.id.clone();
        self.enqueue_message(message, false, cx);
        if self.stopping && !crate::hold::active(cx) {
            self.follow_ups.continuations.push_back(id);
            if self.follow_ups.requested.is_none() {
                self.follow_ups.requested = self.follow_ups.continuations.front().cloned();
            }
        }
    }
}
