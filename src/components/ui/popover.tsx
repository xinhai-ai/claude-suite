import * as React from "react";
import { motion, AnimatePresence } from "framer-motion";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";

interface PopoverProps {
  /**
   * The trigger element
   */
  trigger: React.ReactNode;
  /**
   * The content to display in the popover
   */
  content: React.ReactNode;
  /**
   * Whether the popover is open
   */
  open?: boolean;
  /**
   * Callback when the open state changes
   */
  onOpenChange?: (open: boolean) => void;
  /**
   * Optional className for the content
   */
  className?: string;
  /**
   * Alignment of the popover relative to the trigger
   */
  align?: "start" | "center" | "end";
  /**
   * Side of the trigger to display the popover
   */
  side?: "top" | "bottom";
  /**
   * Higher z-index for modal-like behavior (e.g., for status indicators)
   */
  modal?: boolean;
}

/**
 * Popover component for displaying floating content
 * 
 * @example
 * <Popover
 *   trigger={<Button>Click me</Button>}
 *   content={<div>Popover content</div>}
 *   side="top"
 * />
 */
export const Popover: React.FC<PopoverProps> = ({
  trigger,
  content,
  open: controlledOpen,
  onOpenChange,
  className,
  align = "center",
  side = "bottom",
  modal = false,
}) => {
  const [internalOpen, setInternalOpen] = React.useState(false);
  const open = controlledOpen !== undefined ? controlledOpen : internalOpen;
  const setOpen = onOpenChange || setInternalOpen;

  const triggerRef = React.useRef<HTMLDivElement>(null);
  const contentRef = React.useRef<HTMLDivElement>(null);
  const [triggerRect, setTriggerRect] = React.useState<DOMRect | null>(null);
  
  // Update trigger position when opened (for modal popovers)
  React.useEffect(() => {
    if (open && modal && triggerRef.current) {
      const rect = triggerRef.current.getBoundingClientRect();
      setTriggerRect(rect);
    }
  }, [open, modal]);

  // Close on click outside
  React.useEffect(() => {
    if (!open) return;

    const handleClickOutside = (event: MouseEvent) => {
      if (
        triggerRef.current &&
        contentRef.current &&
        !triggerRef.current.contains(event.target as Node) &&
        !contentRef.current.contains(event.target as Node)
      ) {
        setOpen(false);
      }
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [open, setOpen]);
  
  // Close on escape
  React.useEffect(() => {
    if (!open) return;
    
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setOpen(false);
      }
    };
    
    document.addEventListener("keydown", handleEscape);
    return () => document.removeEventListener("keydown", handleEscape);
  }, [open, setOpen]);
  
  const alignClass = {
    start: "left-0",
    center: "left-1/2 -translate-x-1/2",
    end: "right-0",
  }[align];

  const sideClass = side === "top" ? "bottom-full mb-2" : "top-full mt-2";
  const animationY = side === "top" ? { initial: 10, exit: 10 } : { initial: -10, exit: -10 };

  // Calculate position for modal popovers
  const getModalPosition = () => {
    if (!modal || !triggerRect) return {};

    const spacing = 8; // 2 * 4px (mb-2/mt-2)
    let top = side === "top"
      ? triggerRect.top - spacing
      : triggerRect.bottom + spacing;

    let left = triggerRect.left;
    if (align === "center") {
      left = triggerRect.left + triggerRect.width / 2;
    } else if (align === "end") {
      left = triggerRect.right;
    }

    // For top positioning, we need to account for the content height
    // We'll use transform to position it correctly
    const transforms = [];
    if (align === "center") {
      transforms.push("translateX(-50%)");
    }
    if (side === "top") {
      transforms.push("translateY(-100%)");
    }

    return {
      position: "fixed" as const,
      top: `${top}px`,
      left: `${left}px`,
      transform: transforms.length > 0 ? transforms.join(" ") : undefined,
    };
  };
  
  return (
    <div className="relative inline-block">
      <div
        ref={triggerRef}
        onClick={() => setOpen(!open)}
      >
        {trigger}
      </div>
      
      <AnimatePresence>
        {open && !modal && (
          <motion.div
            ref={contentRef}
            initial={{ opacity: 0, scale: 0.95, y: animationY.initial }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: animationY.exit }}
            transition={{ duration: 0.15 }}
            className={cn(
              "absolute min-w-[200px] rounded-md border border-border bg-popover p-4 text-popover-foreground shadow-md z-50",
              sideClass,
              alignClass,
              className
            )}
          >
            {content}
          </motion.div>
        )}
      </AnimatePresence>

      {/* Modal popover rendered via portal */}
      {modal && open && triggerRect && createPortal(
        <AnimatePresence>
          <motion.div
            ref={contentRef}
            initial={{ opacity: 0, scale: 0.95, y: animationY.initial }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.95, y: animationY.exit }}
            transition={{ duration: 0.15 }}
            className={cn(
              "min-w-[200px] rounded-md border border-border bg-popover p-4 text-popover-foreground shadow-md z-[70]",
              className
            )}
            style={getModalPosition()}
          >
            {content}
          </motion.div>
        </AnimatePresence>,
        document.body
      )}
    </div>
  );
}; 