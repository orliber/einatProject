// "ביטול" over text she typed, the way the report page and the section page ask it: an editor
// whose text did not change closes at once; one she changed asks "לבטל את מה שכתבת כאן? הטקסט
// לא נשמר." with "כן, לבטל" and "להמשיך לערוך". Escape is "ביטול"; a second Escape takes the
// question back, it never answers it. Only "כן, לבטל" drops her text.
import { useState, type KeyboardEvent } from "react";

export interface CancelAsk {
  /** The question is showing, for the editor that is open now. */
  asking: boolean;
  /** "ביטול": closes at once when nothing changed, else asks. */
  cancel: () => void;
  /** For the editor's box: Escape is "ביטול", and a second one takes the question back. */
  onKeyDown: (e: KeyboardEvent) => void;
  /** "כן, לבטל". */
  confirm: () => void;
  /** "להמשיך לערוך": the question goes and the focus goes back to her text. */
  keep: () => void;
}

/**
 * `open`: what is being edited (a paragraph's id), or `null` when no editor is open: a question
 * about an editor that closed some other way (saved, another one opened) is gone with it.
 * `changed` reads the box now; `close` drops the text; `focus` puts her back in the box.
 * `busy` (a save under way): Escape does nothing, as "ביטול" is off then.
 */
export function useCancelAsk({ open, changed, close, focus, busy = false }: {
  open: string | null;
  changed: () => boolean;
  close: () => void;
  focus: () => void;
  busy?: boolean;
}): CancelAsk {
  const [askedFor, setAskedFor] = useState<string | null>(null);
  const asking = open !== null && askedFor === open;
  const confirm = () => {
    setAskedFor(null);
    close();
  };
  const cancel = () => {
    if (open === null || busy) return;
    if (changed()) setAskedFor(open);
    else confirm();
  };
  return {
    asking,
    cancel,
    confirm,
    keep: () => {
      setAskedFor(null);
      focus();
    },
    onKeyDown: (e) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      if (busy) return;
      if (asking) setAskedFor(null);
      else cancel();
    },
  };
}

/** The question itself, in place of the editor's buttons. `label` names the group ("לבטל את העריכה?"). */
export function CancelQuestion({ ask, label }: { ask: CancelAsk; label: string }) {
  return (
    <div className="row" role="group" aria-label={label}>
      <span className="small grow">לבטל את מה שכתבת כאן? הטקסט לא נשמר.</span>
      <button type="button" className="btn btn-small danger-text" onClick={ask.confirm}>כן, לבטל</button>
      <button type="button" className="btn btn-primary btn-small" onClick={ask.keep}>להמשיך לערוך</button>
    </div>
  );
}
