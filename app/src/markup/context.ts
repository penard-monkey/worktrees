// How an image in the chat asks for the editor. The chat provides this; a view
// that does not (a guest's shared session, an idea or workspace chat, the Files
// pane) gives `null`, and an image there shows no Mark up button. ImagePicture
// may not import the engine door (a guest draws it), so what it needs to ask
// arrives here.
import { createContext } from "react";
import type { MarkupSource } from "./MarkupEditor";

export type MarkupAsk = {
  /** Open the editor on `src`. */
  open: (src: MarkupSource) => void;
  /** A picture Claude was SHOWN (`agent_call_image`) may be marked up only by the
   *  console: that row refuses a paired device, so its button is not drawn. */
  canMarkCall: boolean;
};
export const MarkupContext = createContext<MarkupAsk | null>(null);
