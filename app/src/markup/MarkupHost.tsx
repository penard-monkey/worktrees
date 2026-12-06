// The editor, set into one chat: what it needs from the composer (the rule, the
// harness's line breaks, whether a prompt is waiting) and what it does with the
// result (a chip and notes in the message box, through chat.ts, never a send of
// its own). docs/proposals/chat-image-markup.md §4.3, §4.4.
import { addMarkup, attachProblem, attachmentPrefix, markupDraft, sendRulesFor, useChat, type Target } from "../chat";
import { hostSendCaps, remoteHost } from "../ipc";
import { MarkupEditor, type MarkupResult, type MarkupSource } from "./MarkupEditor";

export function MarkupHost(props: {
  target: Target; harness: string; src: MarkupSource; onClose: () => void;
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
  return <MarkupEditor src={props.src} lineBreaks={rules.lineBreaks} problem={problem} addOff={addOff} onAdd={add} onClose={props.onClose} />;
}
