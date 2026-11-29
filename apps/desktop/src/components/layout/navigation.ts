import {
  LayoutDashboard,
  Receipt,
  ShoppingBag,
  Landmark,
  BookOpen,
  BarChart3,
  Settings,
  type LucideIcon,
} from "lucide-react";

export type NavSection =
  | "overview"
  | "sales"
  | "purchases"
  | "banking"
  | "accounting"
  | "reports"
  | "settings";

export interface NavItem {
  id: NavSection;
  label: string;
  icon: LucideIcon;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "overview", label: "Overview", icon: LayoutDashboard },
  { id: "sales", label: "Sales & Invoices", icon: Receipt },
  { id: "purchases", label: "Purchases & Bills", icon: ShoppingBag },
  { id: "banking", label: "Cash & Banking", icon: Landmark },
  { id: "accounting", label: "Accounting & Ledger", icon: BookOpen },
  { id: "reports", label: "Financial Reports", icon: BarChart3 },
  { id: "settings", label: "Settings & Backup", icon: Settings },
];
