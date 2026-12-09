import type { ReactNode } from "react";
import { motion } from "framer-motion";
import { springs } from "../lib/motion";

export function IconButton({
  label,
  children,
  onClick,
  className = "",
  disabled = false,
  type = "button",
}: {
  label: string;
  children: ReactNode;
  onClick?: () => void;
  className?: string;
  disabled?: boolean;
  type?: "button" | "submit";
}) {
  return (
    <motion.button
      type={type}
      className={`icon-btn ${className}`}
      aria-label={label}
      title={label}
      onClick={onClick}
      disabled={disabled}
      whileHover={{ scale: 1.04 }}
      whileTap={{ scale: 0.92 }}
      transition={springs.snappy}
    >
      {children}
    </motion.button>
  );
}
