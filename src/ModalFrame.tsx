import { useLayoutEffect, useRef, type PropsWithChildren } from "react";
import { createPortal } from "react-dom";

const focusable = 'button:not([disabled]),summary,a[href],input:not([disabled]),select:not([disabled]),textarea:not([disabled]),[tabindex]:not([tabindex="-1"])';

export default function ModalFrame({ label, onClose, className = "modal-backdrop", children }: PropsWithChildren<{label:string;onClose:()=>void;className?:string}>) {
  const root = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  close.current = onClose;
  useLayoutEffect(() => {
    const element = root.current!;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const siblings = [...document.body.children].filter(item => item !== element);
    const previous = siblings.map(item => [item, item.hasAttribute("inert")] as const);
    previous.forEach(([item]) => item.setAttribute("inert", ""));
    const overflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    const controls = () => [...element.querySelectorAll<HTMLElement>(focusable)].filter(item => {
      if (item.closest("[hidden]")) return false;
      for(let ancestor:HTMLElement|null=item;ancestor&&ancestor!==element;ancestor=ancestor.parentElement){
        const style=getComputedStyle(ancestor);
        if(style.display==="none"||style.visibility==="hidden")return false;
        if(ancestor instanceof HTMLDetailsElement&&!ancestor.open&&!ancestor.querySelector("summary")?.contains(item))return false;
      }
      return item.getAttribute("type")!=="hidden";
    });
    const available=controls();
    (available.find(item=>item.matches("input,textarea,select")) || available[0] || element).focus();
    const key = (event: KeyboardEvent) => {
      const dialogs = document.querySelectorAll("[data-lumina-dialog]");
      if (dialogs[dialogs.length - 1] !== element) return;
      if (event.key === "Escape") {
        event.preventDefault(); event.stopPropagation(); close.current();
      } else if (event.key === "Tab") {
        const items = controls();
        const index = items.indexOf(document.activeElement as HTMLElement);
        if (!items.length) {event.preventDefault(); element.focus();}
        else if (event.shiftKey && index <= 0) {event.preventDefault(); items[items.length - 1].focus();}
        else if (!event.shiftKey && (index < 0 || index === items.length - 1)) {event.preventDefault(); items[0].focus();}
      }
    };
    document.addEventListener("keydown", key, true);
    return () => {
      document.removeEventListener("keydown", key, true);
      previous.forEach(([item, inert]) => {if (!inert) item.removeAttribute("inert");});
      document.body.style.overflow = overflow;
      if (opener?.isConnected) opener.focus();
    };
  }, []);
  return createPortal(<div ref={root} data-lumina-dialog role="dialog" aria-modal="true" aria-label={label} tabIndex={-1} className={className}>{children}</div>, document.body);
}
