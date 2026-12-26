import { render, screen } from "@testing-library/react";
import { expect, it } from "vitest";
import type { UnreadFile } from "../api";
import { setLang } from "../i18n";
import { UnreadFiles } from "./UnreadFiles";

const file = (name: string, reason: UnreadFile["reason"]): UnreadFile => ({ name, reason });

it("names the documents, counts the pictures and what is too much", () => {
  setLang("fr");
  const { rerender, container } = render(<UnreadFiles files={[file("plan.dwg", "format"), file("a.jpg", "picture"), file("CR.pdf", "scan"), file("b.jpg", "picture")]} />);
  expect(screen.getByTestId("unread-files")).toHaveTextContent("Pièces jointes que l'IA n'a pas pu lire : plan.dwg (format non lu), CR.pdf (pages scannées), 2 images.");
  rerender(<UnreadFiles files={Array.from({ length: 8 }, (_, i) => file(`${i}.zip`, "format"))} />);
  expect(screen.getByTestId("unread-files")).toHaveTextContent(/5\.zip \(format non lu\), 2 autres\.$/);
  rerender(<UnreadFiles files={[]} />);
  expect(container).toBeEmptyDOMElement();
});
