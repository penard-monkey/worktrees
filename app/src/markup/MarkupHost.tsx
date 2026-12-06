// The editor, set into one chat: what it needs from the composer (the rule, the
// harness's line breaks, whether a prompt is waiting) and what it does with the
// result (a chip and notes in the message box, through chat.ts, never a send of
// its own). docs/proposals/chat-image-markup.md §4.3, §4.4.
import { addMarkup, attachProblem, attachmentPrefix, composerEmpty, markupDraft, sendDraft, sendRulesFor, useChat, type Target } from "../chat";
import { hostSendCaps, remoteHost } from "../ipc";
import { MarkupEditor, type MarkupResult, type MarkupSource } from "./MarkupEditor";

export function MarkupHost(props: {
  target: Target; harness: string; agent: string;
  /** A prompt is waiting: the composer is blocked, and so is Send now. */
  waiting: boolean;
  src: MarkupSource; onClose: () => void;
  /** The marked image is in the message box: give the field the keyboard. */
  onAdded: () => void;
}) {
  const { target } = props;
  const v = useChat(target.path);
  const rules = sendRulesFor(props.harness, remoteHost() !== null, hostSendCaps());
  const prefix = attachmentPrefix(target);
  // The rule for the message this would make: after what is typed, one more file.
  const problem = (text: string) => attachProblem(markupDraft(v.draft, text, rules), v.attachments.length + 1, rules, prefix);
  const addOff = v.sending ? "A message is being sent." : v.attachOff ?? null;
  const add = (r: MarkupResult) => {
    const why = addMarkup(target, r.blob, r.name, r.text, rules);
    if (why) throw new Error(why);
    props.onClose();
    props.onAdded();
  };
  // Send now is the default when the message box is empty (the owner, 2026-12-06);
  // otherwise the editor only adds, so a draft is never sent by surprise. While a
  // prompt waits the composer is blocked (`canSend`), so Send now says so and Add
  // to message still works: attaching is allowed then (chat-attachments §6).
  const send = composerEmpty(target.path)
    ? { off: props.waiting ? "Answer the prompt to continue" : v.sending ? "A message is being sent." : v.attachOff ?? null }
    : null;
  // The marked image goes into the message box the same way for both buttons;
  // Send now then sends it with `sendDraft`, so the order (upload each file, then
  // one line), the refusal words and the echo are the composer's own. If that
  // fails the chip and the notes stay in the box and the composer says why.
  const sendNow = (r: MarkupResult) => {
    const why = addMarkup(target, r.blob, r.name, r.text, rules);
    if (why) throw new Error(why);
    props.onClose();
    void sendDraft(target, props.agent, rules);
  };
  return <MarkupEditor src={props.src} lineBreaks={rules.lineBreaks} problem={problem} addOff={addOff} send={send} onAdd={add} onSend={sendNow} onClose={props.onClose} />;
}
