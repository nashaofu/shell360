import { clsx } from "clsx";
import type { CSSProperties } from "react";
import { useCallback, useEffect, useState } from "react";
import {
  KeyboardIcon,
  SSHLoading,
  TERMINAL_THEMES_MAP,
  type TerminalAtom,
  useTerminal,
  VirtualKeyboard,
  XTerminal,
} from "shared";

import openUrl from "@/utils/openUrl";
import styles from "./index.module.less";

type SSHTerminalProps = {
  item: TerminalAtom;
  style: CSSProperties;
  onClose: () => unknown;
  onOpenAddKey: () => unknown;
};

export default function SSHTerminal({
  item,
  style,
  onClose,
  onOpenAddKey,
}: SSHTerminalProps) {
  const {
    loading,
    error,
    session,
    currentJumpHostChainItem,
    onReConnect,
    onReAuth,
    onSubmitKeyboardInteractive,
    onRetry,
    terminal,
    onTerminalReady,
    onTerminalData,
    onTerminalBinaryData,
    onTerminalResize,
  } = useTerminal({ item, onClose });

  const [showVirtualKeyboard, setShowVirtualKeyboard] = useState(false);

  const terminalSettings = item.host.terminalSettings;
  const hasBlockingState = loading || Boolean(error);
  const showLoadingMask = !terminal || hasBlockingState;
  const showFooter = !hasBlockingState && Boolean(session);

  const onVirtualKeyboardInput = useCallback(
    (data: string) => {
      terminal?.input(data, true);
      terminal?.focus();
    },
    [terminal],
  );

  useEffect(() => {
    const textarea = terminal?.textarea;
    if (!terminal || !textarea) {
      return;
    }

    const onFocus = () => terminal.scrollToBottom();
    textarea.addEventListener("focus", onFocus);
    return () => textarea.removeEventListener("focus", onFocus);
  }, [terminal]);

  useEffect(() => {
    const textarea = terminal?.textarea;
    if (!textarea) {
      return;
    }
    if (showVirtualKeyboard) {
      textarea.readOnly = true;
    }

    return () => {
      textarea.readOnly = false;
    };
  }, [showVirtualKeyboard, terminal]);

  useEffect(() => {
    const screen = terminal?.element?.querySelector(".xterm-screen");
    if (!screen || !terminal || hasBlockingState || showVirtualKeyboard) {
      return;
    }

    let tap: { id: number; x: number; y: number; time: number } | undefined;
    const cancelTap = () => {
      tap = undefined;
    };
    const isNearStart = (touch: Touch) =>
      tap !== undefined &&
      touch.identifier === tap.id &&
      Math.hypot(touch.clientX - tap.x, touch.clientY - tap.y) <= 8;

    const onStart = (event: TouchEvent) => {
      cancelTap();
      if (event.touches.length === 1 && event.composedPath().includes(screen)) {
        const touch = event.touches[0];
        tap = {
          id: touch.identifier,
          x: touch.clientX,
          y: touch.clientY,
          time: event.timeStamp,
        };
      }
    };
    const onMove = (event: TouchEvent) => {
      if (event.touches.length !== 1 || !isNearStart(event.touches[0])) {
        cancelTap();
      }
    };
    const onEnd = (event: TouchEvent) => {
      const isTap =
        tap &&
        event.touches.length === 0 &&
        event.changedTouches.length === 1 &&
        isNearStart(event.changedTouches[0]) &&
        event.timeStamp - tap.time <= 300;
      cancelTap();
      if (isTap) {
        terminal.focus();
      }
    };

    // Capture touches before xterm consumes them without blocking its scrolling.
    const doc = screen.ownerDocument;
    const options = { capture: true, passive: true };
    doc.addEventListener("touchstart", onStart, options);
    doc.addEventListener("touchmove", onMove, options);
    doc.addEventListener("touchend", onEnd, options);
    doc.addEventListener("touchcancel", cancelTap, options);
    return () => {
      doc.removeEventListener("touchstart", onStart, options);
      doc.removeEventListener("touchmove", onMove, options);
      doc.removeEventListener("touchend", onEnd, options);
      doc.removeEventListener("touchcancel", cancelTap, options);
    };
  }, [hasBlockingState, showVirtualKeyboard, terminal]);

  return (
    <div className={styles.root} style={style}>
      <div
        className={clsx(styles.terminal, {
          [styles.terminalHidden]: hasBlockingState,
        })}
        data-paste="true"
      >
        <XTerminal
          className={styles.xterminal}
          fontFamily={terminalSettings?.fontFamily}
          fontSize={terminalSettings?.fontSize}
          theme={TERMINAL_THEMES_MAP.get(terminalSettings?.theme)?.theme}
          onReady={onTerminalReady}
          onData={onTerminalData}
          onBinary={onTerminalBinaryData}
          onResize={onTerminalResize}
          onOpenUrl={openUrl}
        />
      </div>
      {showLoadingMask && (
        <SSHLoading
          host={currentJumpHostChainItem?.host || item.host}
          loading={currentJumpHostChainItem?.loading}
          error={error}
          className={styles.loading}
          onReConnect={onReConnect}
          onReAuth={onReAuth}
          onSubmitKeyboardInteractive={onSubmitKeyboardInteractive}
          onRetry={onRetry}
          onClose={onClose}
          onOpenAddKey={onOpenAddKey}
        />
      )}

      {showFooter && (
        <div className={styles.footer}>
          <div className={styles.footerToolbar}>
            <button
              type="button"
              className={styles.keyboardToggle}
              data-active={showVirtualKeyboard}
              onClick={() => setShowVirtualKeyboard((prev) => !prev)}
            >
              <KeyboardIcon />
            </button>
          </div>

          {showVirtualKeyboard && (
            <VirtualKeyboard
              applicationCursorKeysMode={
                terminal?.modes.applicationCursorKeysMode
              }
              onInput={onVirtualKeyboardInput}
            />
          )}
        </div>
      )}
    </div>
  );
}
