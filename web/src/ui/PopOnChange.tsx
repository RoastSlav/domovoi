/** A state's word that pops once into place when it changes while the page is open. */
import { useState, type ReactNode } from "react";

/** Wraps the tag for `value`; the first value shown stays still, a later one pops once. */
export function PopOnChange({ value, children }: { value: string; children: ReactNode }) {
  const [first] = useState(value);
  return (
    <span key={value} className={value !== first ? "pop" : undefined}>
      {children}
    </span>
  );
}
