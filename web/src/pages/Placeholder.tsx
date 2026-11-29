/** A page that is not built yet: says so plainly instead of pretending to be empty. */
import { DomovoiMark } from "../ui/Domovoi";
import styles from "./Placeholder.module.css";

/** Stands in for a page coming in a later round. */
export function Placeholder({ title }: { title: string }) {
  return (
    <section className={styles.placeholder} aria-labelledby="placeholder-title">
      <DomovoiMark size={52} />
      <h1 id="placeholder-title" className="visually-hidden">
        {title}
      </h1>
      <p>This page is being rebuilt. It comes in a later round.</p>
    </section>
  );
}
