// Les pages visitées restent montées (masquées) pour conserver leur état : une analyse,
// une suppression ou un téléchargement en cours reste visible et annulable quand on revient.
// Ce contexte indique à chaque page si elle est affichée.
import { createContext, useContext, useEffect, useRef } from "react";

export const PageActiveContext = createContext(true);

/** Vrai quand la page est l'onglet affiché. */
export function usePageActive(): boolean {
  return useContext(PageActiveContext);
}

/** Appelle `fn` chaque fois que la page redevient visible (pas au premier affichage). */
export function useOnReactivate(fn: () => void) {
  const active = usePageActive();
  const was = useRef(active);
  const cb = useRef(fn);
  cb.current = fn;
  useEffect(() => {
    if (active && !was.current) cb.current();
    was.current = active;
  }, [active]);
}
