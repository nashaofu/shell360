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
    const terminalElement = terminal?.element;
    const screen = terminalElement?.querySelector<HTMLElement>(".xterm-screen");
    if (!terminalElement || !screen) {
      return;
    }

    let startX = 0;
    let startY = 0;
    let lastY = 0;
    let scrolling = false;

    const onTouchStart = (event: TouchEvent) => {
      if (event.touches.length !== 1) {
        scrolling = false;
        return;
      }

      startX = event.touches[0].clientX;
      startY = event.touches[0].clientY;
      lastY = startY;
      scrolling = false;
    };

    const onTouchMove = (event: TouchEvent) => {
      if (event.touches.length !== 1) {
        scrolling = false;
        return;
      }

      const touch = event.touches[0];
      const deltaX = touch.clientX - startX;
      const deltaY = touch.clientY - startY;
      if (!scrolling) {
        if (Math.abs(deltaY) < 8 || Math.abs(deltaY) <= Math.abs(deltaX)) {
          return;
        }
        scrolling = true;
      }

      event.preventDefault();
      const wheelEvent = new WheelEvent("wheel", {
        bubbles: true,
        cancelable: true,
        deltaY: lastY - touch.clientY,
        deltaMode: WheelEvent.DOM_DELTA_PIXEL,
        clientX: touch.clientX,
        clientY: touch.clientY,
      });
      screen.dispatchEvent(wheelEvent);
      lastY = touch.clientY;
    };

    const onTouchEnd = () => {
      scrolling = false;
    };

    terminalElement.addEventListener("touchstart", onTouchStart, {
      passive: true,
    });
    terminalElement.addEventListener("touchmove", onTouchMove, {
      passive: false,
    });
    terminalElement.addEventListener("touchend", onTouchEnd, { passive: true });
    terminalElement.addEventListener("touchcancel", onTouchEnd, {
      passive: true,
    });

    return () => {
      terminalElement.removeEventListener("touchstart", onTouchStart);
      terminalElement.removeEventListener("touchmove", onTouchMove);
      terminalElement.removeEventListener("touchend", onTouchEnd);
      terminalElement.removeEventListener("touchcancel", onTouchEnd);
    };
  }, [terminal]);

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
