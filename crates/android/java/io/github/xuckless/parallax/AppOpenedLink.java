package io.github.xuckless.parallax;

/**
 * The link an {@link IntentReader} gives for an {@code AppOpened}: {@code parallax-opened:<by>\n<page>\n<payload>}
 * (links_opened in crates/parallax/src/app_opened.rs reads it). {@code by} is a name of {@code OPENED_BY_NAME} there.
 */
public final class AppOpenedLink {
  private AppOpenedLink() {}

  /** {@code page} and {@code payload} may be null; a page's line breaks become spaces. */
  public static String of(String by, String page, String payload) {
    String line = page == null ? "" : page.replace('\n', ' ').replace('\r', ' ');
    return "parallax-opened:" + by + "\n" + line + "\n" + (payload == null ? "" : payload);
  }
}
