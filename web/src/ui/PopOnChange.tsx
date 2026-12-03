/** A state's word that pops once into place when it changes while the page is open. */
import { useState, type ReactNode } from "react";

/**
 * Wraps the tag for `value`. The value shown first stays still; every change after that pops
 * once, including a change back to the first value.
 */
export function PopOnChange({ value, children }: { value: string; children: ReactNode }) {
  const [first] = useState(value);
  const [changed, setChanged] = useState(false);
  if (!changed && value !== first) setChanged(true);
  return (
    <span key={value} className={changed || value !== first ? "pop" : undefined}>
      {children}
    </span>
  );
}
