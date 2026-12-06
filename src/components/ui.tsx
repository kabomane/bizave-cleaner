// Bibliothèque de composants animés partagée par toutes les pages.
import { AnimatePresence, animate, motion, useMotionValue, useTransform, type HTMLMotionProps } from "motion/react";
import { Check, Loader2, X } from "lucide-react";
import { useEffect, useId, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";

export const spring = { type: "spring", stiffness: 420, damping: 32, mass: 0.8 } as const;
export const softSpring = { type: "spring", stiffness: 220, damping: 28 } as const;
export const ease = [0.22, 1, 0.36, 1] as const;

export function cx(...c: (string | false | null | undefined)[]) {
  return c.filter(Boolean).join(" ");
}

/* ------------------------------------------------------------------ Button */

type Variant = "primary" | "secondary" | "ghost" | "danger" | "subtle";

interface ButtonProps extends Omit<HTMLMotionProps<"button">, "children"> {
  variant?: Variant;
  size?: "sm" | "md" | "lg";
  icon?: ReactNode;
  loading?: boolean;
  children?: ReactNode;
}

const variants: Record<Variant, string> = {
  primary:
    "text-white grad-accent shadow-[0_8px_24px_-10px_var(--accent)] hover:shadow-[0_10px_30px_-8px_var(--accent)] hover:brightness-[1.06]",
  secondary: "bg-surface text-fg border border-line-strong hover:bg-surface-2 shadow-card",
  ghost: "text-fg-2 hover:text-fg hover:bg-surface-3/70",
  subtle: "bg-accent-soft text-accent hover:brightness-110",
  danger: "text-white bg-danger shadow-[0_8px_24px_-12px_var(--danger)] hover:brightness-110",
};

const sizes = {
  sm: "h-8 px-3 text-[13px] gap-1.5 rounded-lg",
  md: "h-10 px-4 text-sm gap-2 rounded-xl",
  lg: "h-12 px-6 text-[15px] gap-2.5 rounded-2xl",
};

export function Button({ variant = "secondary", size = "md", icon, loading, disabled, className, children, ...rest }: ButtonProps) {
  const off = disabled || loading;
  return (
    <motion.button
      whileHover={off ? undefined : { y: -1 }}
      whileTap={off ? undefined : { scale: 0.96 }}
      transition={spring}
      disabled={off}
      className={cx(
        "relative inline-flex select-none items-center justify-center font-medium whitespace-nowrap transition-[background,box-shadow,filter,color] duration-200 cursor-pointer",
        variants[variant],
        sizes[size],
        off && "opacity-50 cursor-not-allowed",
        className,
      )}
      {...rest}
    >
      <AnimatePresence mode="popLayout" initial={false}>
        {loading ? (
          <motion.span key="l" initial={{ opacity: 0, scale: 0.5 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.5 }}>
            <Loader2 className="size-4 animate-spin" />
          </motion.span>
        ) : icon ? (
          <motion.span key="i" className="inline-flex" initial={{ opacity: 0, scale: 0.5 }} animate={{ opacity: 1, scale: 1 }} exit={{ opacity: 0, scale: 0.5 }}>
            {icon}
          </motion.span>
        ) : null}
      </AnimatePresence>
      {children}
    </motion.button>
  );
}

export function IconButton({ children, label, className, ...rest }: Omit<HTMLMotionProps<"button">, "children"> & { label: string; children: ReactNode }) {
  return (
    <motion.button
      aria-label={label}
      title={label}
      whileHover={{ scale: 1.08 }}
      whileTap={{ scale: 0.9 }}
      transition={spring}
      className={cx("inline-flex size-8 items-center justify-center rounded-lg text-fg-2 hover:bg-surface-3 hover:text-fg cursor-pointer", className)}
      {...rest}
    >
      {children}
    </motion.button>
  );
}

/* -------------------------------------------------------------------- Card */

export function Card({ className, children, hover, ...rest }: HTMLMotionProps<"div"> & { hover?: boolean; children?: ReactNode }) {
  return (
    <motion.div
      whileHover={hover ? { y: -2, boxShadow: "var(--shadow-lg)" } : undefined}
      transition={softSpring}
      className={cx("rounded-2xl border border-line bg-surface shadow-card", className)}
      {...rest}
    >
      {children}
    </motion.div>
  );
}

/* -------------------------------------------------------------- Stagger */

export const staggerParent = {
  hidden: {},
  show: { transition: { staggerChildren: 0.045, delayChildren: 0.04 } },
};

export const staggerItem = {
  hidden: { opacity: 0, y: 10, scale: 0.985 },
  show: { opacity: 1, y: 0, scale: 1, transition: { duration: 0.42, ease } },
};

export function Stagger({ children, className }: { children: ReactNode; className?: string }) {
  return (
    <motion.div variants={staggerParent} initial="hidden" animate="show" className={className}>
      {children}
    </motion.div>
  );
}

export function Item({ children, className, ...rest }: HTMLMotionProps<"div"> & { children?: ReactNode }) {
  return (
    <motion.div variants={staggerItem} className={className} {...rest}>
      {children}
    </motion.div>
  );
}

/* --------------------------------------------------------------- Swap */

/** Transition entre états d'une même vue (sélection → analyse → résultats…). */
export function Swap({ id, children, className }: { id: string; children: ReactNode; className?: string }) {
  return (
    <AnimatePresence mode="wait" initial={false}>
      <motion.div
        key={id}
        className={className}
        initial={{ opacity: 0, y: 14, filter: "blur(6px)" }}
        animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
        exit={{ opacity: 0, y: -10, filter: "blur(6px)" }}
        transition={{ duration: 0.32, ease }}
      >
        {children}
      </motion.div>
    </AnimatePresence>
  );
}

/* --------------------------------------------------------- Animated number */

export function AnimatedNumber({ value, format, className }: { value: number; format: (v: number) => string; className?: string }) {
  const mv = useMotionValue(0);
  const [text, setText] = useState(format(0));
  useEffect(() => {
    const c = animate(mv, value, { duration: 1.1, ease });
    const un = mv.on("change", (v) => setText(format(v)));
    return () => {
      c.stop();
      un();
    };
  }, [value, format, mv]);
  return <span className={cx("tabular", className)}>{text}</span>;
}

/* ------------------------------------------------------------- Progress */

export function ProgressBar({ value, indeterminate, className, tone = "accent" }: { value?: number; indeterminate?: boolean; className?: string; tone?: "accent" | "warning" | "danger" | "success" }) {
  const bg = { accent: "grad-accent", warning: "bg-warning", danger: "bg-danger", success: "bg-success" }[tone];
  return (
    <div className={cx("relative h-2 w-full overflow-hidden rounded-full bg-surface-3", className)}>
      {indeterminate ? (
        <motion.div
          className={cx("absolute inset-y-0 w-1/3 rounded-full", bg)}
          initial={{ x: "-100%" }}
          animate={{ x: "300%" }}
          transition={{ repeat: Infinity, duration: 1.3, ease: "easeInOut" }}
        />
      ) : (
        <motion.div
          className={cx("h-full rounded-full", bg)}
          initial={{ width: 0 }}
          animate={{ width: `${Math.max(0, Math.min(100, (value ?? 0) * 100))}%` }}
          transition={{ duration: 0.6, ease }}
        />
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ Ring */

export function Ring({ value, size = 140, stroke = 12, children, gradient = true, color }: { value: number; size?: number; stroke?: number; children?: ReactNode; gradient?: boolean; color?: string }) {
  const id = useId();
  const r = (size - stroke) / 2;
  const c = 2 * Math.PI * r;
  const v = Math.max(0, Math.min(1, value));
  return (
    <div className="relative" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="-rotate-90">
        <defs>
          <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
            <stop offset="0%" stopColor="var(--accent-2)" />
            <stop offset="100%" stopColor="var(--accent)" />
          </linearGradient>
        </defs>
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke="var(--surface-3)" strokeWidth={stroke} />
        <motion.circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={gradient ? `url(#${id})` : color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={c}
          initial={{ strokeDashoffset: c }}
          animate={{ strokeDashoffset: c * (1 - v) }}
          transition={{ duration: 1.2, ease }}
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center text-center">{children}</div>
    </div>
  );
}

/* ------------------------------------------------------------- Sparkline */

export function Sparkline({ data, max, height = 48, color = "var(--accent)" }: { data: number[]; max?: number; height?: number; color?: string }) {
  const id = useId();
  const w = 200;
  const m = max ?? Math.max(1, ...data);
  const pts = data.map((d, i) => [(i / Math.max(1, data.length - 1)) * w, height - (d / m) * (height - 4) - 2]);
  const line = pts.map((p, i) => `${i ? "L" : "M"}${p[0].toFixed(1)},${p[1].toFixed(1)}`).join(" ");
  const area = `${line} L${w},${height} L0,${height} Z`;
  return (
    <svg viewBox={`0 0 ${w} ${height}`} preserveAspectRatio="none" className="w-full" style={{ height }}>
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.28" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      {data.length > 1 && (
        <>
          <motion.path d={area} fill={`url(#${id})`} animate={{ d: area }} transition={{ duration: 0.5, ease }} />
          <motion.path d={line} fill="none" stroke={color} strokeWidth="2" strokeLinejoin="round" animate={{ d: line }} transition={{ duration: 0.5, ease }} />
        </>
      )}
    </svg>
  );
}

/* --------------------------------------------------------------- Toggle */

export function Toggle({ checked, onChange, label, disabled }: { checked: boolean; onChange: (v: boolean) => void; label?: string; disabled?: boolean }) {
  return (
    <button
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx(
        "relative inline-flex h-6 w-11 shrink-0 items-center rounded-full p-0.5 transition-colors duration-300 cursor-pointer",
        checked ? "grad-accent" : "bg-surface-3",
        disabled && "opacity-40 cursor-not-allowed",
      )}
    >
      <motion.span layout transition={spring} className={cx("size-5 rounded-full bg-white shadow-md", checked ? "ml-auto" : "ml-0")} />
    </button>
  );
}

/* ------------------------------------------------------------- Checkbox */

export function Checkbox({ checked, onChange, disabled, label }: { checked: boolean; onChange?: (v: boolean) => void; disabled?: boolean; label?: string }) {
  return (
    <motion.button
      role="checkbox"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      whileTap={disabled ? undefined : { scale: 0.85 }}
      onClick={(e) => {
        e.stopPropagation();
        onChange?.(!checked);
      }}
      className={cx(
        "relative inline-flex size-5 shrink-0 items-center justify-center rounded-md border transition-colors duration-200 cursor-pointer",
        checked ? "grad-accent border-transparent" : "border-line-strong bg-surface",
        disabled && "opacity-40 cursor-not-allowed",
      )}
    >
      <svg viewBox="0 0 16 16" className="size-3.5 text-white">
        <motion.path
          d="M3.5 8.5l3 3 6-7"
          fill="none"
          stroke="currentColor"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
          initial={false}
          animate={{ pathLength: checked ? 1 : 0, opacity: checked ? 1 : 0 }}
          transition={{ duration: 0.25, ease }}
        />
      </svg>
    </motion.button>
  );
}

/* ------------------------------------------------------------ Segmented */

export function Segmented<T extends string>({ value, options, onChange, size = "md" }: { value: T; options: { value: T; label: ReactNode }[]; onChange: (v: T) => void; size?: "sm" | "md" }) {
  const id = useId();
  return (
    <div className="inline-flex rounded-xl bg-surface-3 p-1">
      {options.map((o) => (
        <button
          key={o.value}
          onClick={() => onChange(o.value)}
          className={cx(
            "relative rounded-lg font-medium transition-colors cursor-pointer",
            size === "sm" ? "px-3 py-1 text-xs" : "px-4 py-1.5 text-[13px]",
            value === o.value ? "text-fg" : "text-fg-2 hover:text-fg",
          )}
        >
          {value === o.value && <motion.span layoutId={`seg-${id}`} transition={spring} className="absolute inset-0 rounded-lg bg-surface shadow-card" />}
          <span className="relative inline-flex items-center gap-1.5">{o.label}</span>
        </button>
      ))}
    </div>
  );
}

/* ---------------------------------------------------------------- Badge */

export function Badge({ tone = "neutral", children, icon }: { tone?: "neutral" | "accent" | "success" | "warning" | "danger"; children: ReactNode; icon?: ReactNode }) {
  const t = {
    neutral: "bg-surface-3 text-fg-2",
    accent: "bg-accent-soft text-accent",
    success: "bg-success-soft text-success",
    warning: "bg-warning-soft text-warning",
    danger: "bg-danger-soft text-danger",
  }[tone];
  return (
    <span className={cx("inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[11px] font-semibold tracking-wide whitespace-nowrap", t)}>
      {icon}
      {children}
    </span>
  );
}

/* ---------------------------------------------------------------- Modal */

export function Modal({ open, onClose, children, width = 520, dismissable = true }: { open: boolean; onClose: () => void; children: ReactNode; width?: number; dismissable?: boolean }) {
  useEffect(() => {
    if (!open || !dismissable) return;
    const h = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", h);
    return () => window.removeEventListener("keydown", h);
  }, [open, onClose, dismissable]);

  return createPortal(
    <AnimatePresence>
      {open && (
        <motion.div className="fixed inset-0 z-50 flex items-center justify-center p-6" initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }}>
          <motion.div
            className="absolute inset-0 bg-black/30 backdrop-blur-[6px]"
            onClick={() => dismissable && onClose()}
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
          />
          <motion.div
            role="dialog"
            aria-modal="true"
            className="relative max-h-[86vh] w-full overflow-hidden rounded-3xl border border-line bg-surface shadow-pop"
            style={{ maxWidth: width }}
            initial={{ opacity: 0, scale: 0.92, y: 24 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: 12 }}
            transition={{ type: "spring", stiffness: 380, damping: 30 }}
          >
            {dismissable && (
              <IconButton label="Fermer" onClick={onClose} className="absolute top-4 right-4 z-10">
                <X className="size-4" />
              </IconButton>
            )}
            <div className="scroll-area max-h-[86vh]">{children}</div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>,
    document.body,
  );
}

/* --------------------------------------------------------- Page header */

export function PageHeader({ title, subtitle, actions }: { title: string; subtitle?: string; actions?: ReactNode }) {
  return (
    <div className="mb-7 flex items-end justify-between gap-6">
      <div className="min-w-0">
        <motion.h1
          initial={{ opacity: 0, y: 8 }}
          animate={{ opacity: 1, y: 0 }}
          transition={{ duration: 0.4, ease }}
          className="font-[family-name:var(--font-display)] text-[28px] leading-tight font-semibold tracking-tight"
        >
          {title}
        </motion.h1>
        {subtitle && (
          <motion.p initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: 0.08, duration: 0.4 }} className="mt-1.5 max-w-2xl text-sm text-fg-2">
            {subtitle}
          </motion.p>
        )}
      </div>
      {actions && (
        <motion.div initial={{ opacity: 0, x: 8 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: 0.1, duration: 0.4, ease }} className="flex shrink-0 items-center gap-2">
          {actions}
        </motion.div>
      )}
    </div>
  );
}

export function SectionTitle({ children, right }: { children: ReactNode; right?: ReactNode }) {
  return (
    <div className="mb-3 flex items-center justify-between">
      <h2 className="text-[13px] font-semibold tracking-wide text-fg-2 uppercase">{children}</h2>
      {right}
    </div>
  );
}

/* --------------------------------------------------------------- States */

export function EmptyState({ icon, title, text, action }: { icon: ReactNode; title: string; text?: string; action?: ReactNode }) {
  return (
    <motion.div initial={{ opacity: 0, scale: 0.97 }} animate={{ opacity: 1, scale: 1 }} transition={{ duration: 0.4, ease }} className="flex flex-col items-center justify-center py-16 text-center">
      <motion.div
        initial={{ scale: 0.6, rotate: -8 }}
        animate={{ scale: 1, rotate: 0 }}
        transition={{ type: "spring", stiffness: 260, damping: 16, delay: 0.05 }}
        className="mb-4 flex size-14 items-center justify-center rounded-2xl bg-surface-3 text-fg-2"
      >
        {icon}
      </motion.div>
      <p className="font-medium">{title}</p>
      {text && <p className="mt-1 max-w-sm text-sm text-fg-2">{text}</p>}
      {action && <div className="mt-5">{action}</div>}
    </motion.div>
  );
}

export function ErrorBox({ text, onRetry, retryLabel }: { text: string; onRetry?: () => void; retryLabel?: string }) {
  return (
    <motion.div initial={{ opacity: 0, y: 6 }} animate={{ opacity: 1, y: 0 }} className="flex items-center justify-between gap-4 rounded-2xl border border-danger/20 bg-danger-soft px-4 py-3 text-sm text-danger">
      <span>{text}</span>
      {onRetry && (
        <Button size="sm" variant="ghost" onClick={onRetry}>
          {retryLabel}
        </Button>
      )}
    </motion.div>
  );
}

export function Notice({ icon, children, tone = "neutral" }: { icon?: ReactNode; children: ReactNode; tone?: "neutral" | "warning" | "accent" | "danger" }) {
  const t = {
    neutral: "bg-surface-2 text-fg-2 border-line",
    warning: "bg-warning-soft text-warning border-warning/20",
    accent: "bg-accent-soft text-accent border-accent/20",
    danger: "bg-danger-soft text-danger border-danger/20",
  }[tone];
  return (
    <div className={cx("flex items-start gap-2.5 rounded-xl border px-3.5 py-2.5 text-[13px] leading-relaxed", t)}>
      {icon && <span className="mt-0.5 shrink-0">{icon}</span>}
      <div>{children}</div>
    </div>
  );
}

export function Skeleton({ className }: { className?: string }) {
  return (
    <div className={cx("relative overflow-hidden rounded-xl bg-surface-3", className)}>
      <motion.div
        className="absolute inset-0 -translate-x-full bg-gradient-to-r from-transparent via-white/25 to-transparent dark:via-white/5"
        animate={{ x: ["-100%", "100%"] }}
        transition={{ repeat: Infinity, duration: 1.4, ease: "easeInOut" }}
      />
    </div>
  );
}

/* --------------------------------------------------------------- Success */

export function SuccessMark({ tone = "success", size = 72 }: { tone?: "success" | "warning" | "danger"; size?: number }) {
  const col = { success: "var(--success)", warning: "var(--warning)", danger: "var(--danger)" }[tone];
  return (
    <motion.div
      initial={{ scale: 0.4, opacity: 0 }}
      animate={{ scale: 1, opacity: 1 }}
      transition={{ type: "spring", stiffness: 260, damping: 15 }}
      className="relative flex items-center justify-center rounded-full"
      style={{ width: size, height: size, background: `color-mix(in srgb, ${col} 14%, transparent)` }}
    >
      <motion.span
        className="absolute inset-0 rounded-full"
        style={{ border: `2px solid ${col}` }}
        initial={{ scale: 1, opacity: 0.6 }}
        animate={{ scale: 1.5, opacity: 0 }}
        transition={{ duration: 1.1, ease: "easeOut", delay: 0.2 }}
      />
      {tone === "success" ? (
        <svg viewBox="0 0 24 24" style={{ width: size * 0.45, height: size * 0.45 }}>
          <motion.path
            d="M5 12.5l4.5 4.5L19 7.5"
            fill="none"
            stroke={col}
            strokeWidth="2.6"
            strokeLinecap="round"
            strokeLinejoin="round"
            initial={{ pathLength: 0 }}
            animate={{ pathLength: 1 }}
            transition={{ duration: 0.5, delay: 0.15, ease }}
          />
        </svg>
      ) : (
        <motion.span initial={{ scale: 0 }} animate={{ scale: 1 }} transition={{ delay: 0.15, ...spring }} style={{ color: col }}>
          {tone === "warning" ? <span className="text-3xl font-bold">!</span> : <X style={{ width: size * 0.4, height: size * 0.4 }} />}
        </motion.span>
      )}
    </motion.div>
  );
}

/* --------------------------------------------------------- Scan visual */

export function ScanOrb({ size = 168, children }: { size?: number; children?: ReactNode }) {
  return (
    <div className="relative flex items-center justify-center" style={{ width: size, height: size }}>
      {[0, 1, 2].map((i) => (
        <motion.span
          key={i}
          className="absolute inset-0 rounded-full border border-accent/40"
          initial={{ scale: 0.6, opacity: 0.8 }}
          animate={{ scale: 1.25, opacity: 0 }}
          transition={{ repeat: Infinity, duration: 2.4, delay: i * 0.8, ease: "easeOut" }}
        />
      ))}
      <motion.div
        className="absolute inset-[18%] rounded-full grad-accent opacity-90 blur-[1px]"
        animate={{ scale: [1, 1.05, 1] }}
        transition={{ repeat: Infinity, duration: 2, ease: "easeInOut" }}
      />
      <motion.div
        className="absolute inset-[14%] rounded-full"
        style={{ background: "conic-gradient(from 0deg, transparent 0deg, rgba(255,255,255,0.55) 60deg, transparent 120deg)" }}
        animate={{ rotate: 360 }}
        transition={{ repeat: Infinity, duration: 1.6, ease: "linear" }}
      />
      <div className="relative text-white">{children}</div>
    </div>
  );
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="rounded-md border border-line-strong bg-surface-2 px-1.5 py-0.5 font-mono text-[11px] text-fg-2">{children}</kbd>;
}

export { Check };

/** Effet de barre de taille proportionnelle, animée à l'apparition. */
export function SizeBar({ ratio, delay = 0 }: { ratio: number; delay?: number }) {
  const w = useMotionValue(0);
  const width = useTransform(w, (v) => `${v * 100}%`);
  useEffect(() => {
    const c = animate(w, Math.max(0.01, Math.min(1, ratio)), { duration: 0.8, delay, ease });
    return () => c.stop();
  }, [ratio, delay, w]);
  return (
    <div className="h-1.5 w-full overflow-hidden rounded-full bg-surface-3">
      <motion.div className="h-full rounded-full grad-accent" style={{ width }} />
    </div>
  );
}
