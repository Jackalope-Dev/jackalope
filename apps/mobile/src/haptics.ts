const patterns = { tap: [8], success: [10, 40, 14], warning: [20, 60, 20] };

/**
 * A short buzz for a tap that did something, where the WebView can vibrate (Android).
 * iOS exposes no web haptics, so this is silent there.
 */
export function haptic(kind: keyof typeof patterns = 'tap') {
  try {
    navigator.vibrate?.(patterns[kind]);
  } catch {
    // Vibration is a courtesy; a WebView that refuses it changes nothing.
  }
}
