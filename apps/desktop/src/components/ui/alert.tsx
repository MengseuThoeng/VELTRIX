import * as React from "react";
import { AlertCircle, CheckCircle2, Info, AlertTriangle } from "lucide-react";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "@/lib/utils";

const alertVariants = cva("flex items-start gap-3 rounded-md border p-3.5 text-sm", {
  variants: {
    variant: {
      info: "border-border bg-card text-foreground",
      success: "border-emerald-500/30 bg-emerald-500/10 text-emerald-800 dark:text-emerald-300",
      warning: "border-amber-500/30 bg-amber-500/10 text-amber-800 dark:text-amber-300",
      destructive: "border-destructive/30 bg-destructive/10 text-destructive",
    },
  },
  defaultVariants: {
    variant: "info",
  },
});

const ICONS = {
  info: Info,
  success: CheckCircle2,
  warning: AlertTriangle,
  destructive: AlertCircle,
};

export interface AlertProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof alertVariants> {
  title?: string;
}

export function Alert({ className, variant = "info", title, children, ...props }: AlertProps) {
  const key = variant ?? "info";
  const Icon = ICONS[key];
  return (
    <div role="alert" className={cn(alertVariants({ variant }), className)} {...props}>
      <Icon className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
      <div className="flex-1 text-[13px] leading-relaxed">
        {title && <div className="mb-0.5 font-semibold">{title}</div>}
        <div>{children}</div>
      </div>
    </div>
  );
}
