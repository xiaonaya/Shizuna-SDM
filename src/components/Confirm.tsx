import {
  createContext,
  useCallback,
  useContext,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { AnimatePresence, motion } from "framer-motion";
import { ErrorIcon } from "./errors/ErrorIcons";
import { dialogVariants, scrimVariants, springs } from "../lib/motion";

export interface ConfirmOptions {
  title: string;
  message?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
  icon?: string;
}

interface ConfirmState extends ConfirmOptions {
  resolve: (value: boolean) => void;
}

const ConfirmContext = createContext<(options: ConfirmOptions) => Promise<boolean>>(
  async () => false,
);

export function useConfirm() {
  return useContext(ConfirmContext);
}

export function ConfirmProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<ConfirmState | null>(null);
  const pending = useRef<((value: boolean) => void) | null>(null);

  const confirm = useCallback((options: ConfirmOptions) => {
    return new Promise<boolean>((resolve) => {
      pending.current?.(false);
      pending.current = resolve;
      setState({ ...options, resolve });
    });
  }, []);

  const settle = useCallback((value: boolean) => {
    const resolve = pending.current;
    pending.current = null;
    setState(null);
    resolve?.(value);
  }, []);

  const value = useMemo(() => confirm, [confirm]);

  return (
    <ConfirmContext.Provider value={value}>
      {children}
      <AnimatePresence>
        {state && (
          <motion.div
            className="scrim"
            variants={scrimVariants}
            initial="initial"
            animate="animate"
            exit="exit"
            onClick={() => settle(false)}
          >
            <motion.div
              className="confirm-card"
              variants={dialogVariants}
              initial="initial"
              animate="animate"
              exit="exit"
              onClick={(event) => event.stopPropagation()}
              role="dialog"
              aria-modal="true"
            >
              <div className={`confirm-icon ${state.danger ? "danger" : ""}`}>
                <ErrorIcon name={state.icon ?? "RippleQuestion"} size={26} />
              </div>
              <div className="confirm-copy">
                <h3>{state.title}</h3>
                {state.message && <p>{state.message}</p>}
              </div>
              <div className="confirm-actions">
                <button
                  type="button"
                  className="btn-text"
                  onClick={() => settle(false)}
                >
                  {state.cancelLabel ?? "取消"}
                </button>
                <motion.button
                  type="button"
                  className={`confirm-ok ${state.danger ? "danger" : ""}`}
                  onClick={() => settle(true)}
                  whileHover={{ scale: 1.02 }}
                  whileTap={{ scale: 0.96 }}
                  transition={springs.snappy}
                >
                  {state.confirmLabel ?? "确定"}
                </motion.button>
              </div>
            </motion.div>
          </motion.div>
        )}
      </AnimatePresence>
    </ConfirmContext.Provider>
  );
}
