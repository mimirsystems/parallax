#[cfg(test)]
mod tests {
    use super::*;
    use std::str;

    #[test]
    fn test_write_collapse_whitespace() {
        for &(input, expected, preceding_whitespace) in &[
            ("", "", false),
            ("  ", " ", false),
            ("   ", " ", false),
            ("   ", "", true),
            (" x      y  ", " x y ", false),
            (" x      y  ", "x y ", true),
            (" x   \n  \t \n   y  ", " x y ", false),
            (" x   \n  \t \n   y  ", "x y ", true),
        ] {
            let mut w = vec![];
            let mut minifier = Minifier::new(&mut w);
            minifier.preceding_whitespace = preceding_whitespace;
            minifier
                .write_collapse_whitespace(
                    input.as_bytes(),
                    reserved_entity,
                    Some(preceding_whitespace),
                )
                .unwrap();

            let s = str::from_utf8(&w).unwrap();

            assert_eq!(expected, s);
        }
    }

    #[test]
    fn test_omit_tags() {
        for &(input, expected, collapse_whitespace, preserve_comments) in &[
            // <html>
            ("<html>", "", true, false),
            // Comments ignored
            ("<html><!-- -->", "", true, false),
            // Comments preserved
            ("<html>     <!-- -->    ", "<html><!-- -->", true, true),
            ("<html><!-- --></html>", "<html><!-- -->", true, true),
            (
                "<html><!-- --></html><!-- -->",
                "<html><!-- --></html><!-- -->",
                true,
                true,
            ),
            (
                "<html>    <!-- -->    </html>    <!-- -->    ",
                "<html><!-- --></html><!-- -->",
                true,
                true,
            ),
            (
                "<html>    <!-- -->    </html>    <!-- -->    ",
                // <body> is implicitly added to the DOM
                "<html><!-- --><body>        </html><!-- -->",
                false,
                true,
            ),
            // <head>
            (
                "<html>   <head>   <title>A</title>     </head>   <body><p>     B  </p> </body>",
                "<title>A</title><p>B",
                true,
                false,
            ),
            (
                "<html>   <head>   <title>A</title>     </head>   <body><p>     B  </p> </body>",
                "<head>   <title>A</title>     </head>   <p>     B   ",
                false,
                false,
            ),
            (
                "<html>   <head><!-- -->   <title>A</title>     </head>   <body><p>     B  </p> </body>",
                "<head><!-- --><title>A</title><p>B",
                true,
                true,
            ),
            // <body>
            ("<body>", "", true, false),
            (
                "<body>    <script>let x = 1;</script>   ",
                "<body><script>let x = 1;</script>",
                true,
                false,
            ),
            (
                "<body>        <style>body{margin:1em}</style>",
                "<body><style>body{margin:1em}</style>",
                true,
                false,
            ),
            ("<body>    <p>A", "<p>A", true, false),
            ("<body id=main>    <p>A", "<body id=main><p>A", true, false),
            // Retain whitespace, whitespace before <p>
            (
                "    <body>    <p>A      ",
                "<body>    <p>A      ",
                false,
                false,
            ),
            // Retain whitespace, touching <p>
            ("<body><p>A</body>", "<p>A", false, false),
            // Comments ignored
            ("<body><p>A</body><!-- -->", "<p>A", false, false),
            // Comments preserved
            (
                "<body><p>A</body><!-- -->",
                "<body><p>A</body><!-- -->",
                false,
                true,
            ),
            // Retain end tag if touching inline element
            (
                "<p>Some text</p><button></button>",
                "<p>Some text</p><button></button>",
                false,
                false,
            ),
            // The end tag is kept when the paragraph ends a parent the
            // parser closes it out of, such as <a>.
            ("<a><p>A</p></a>", "<a><p>A</p></a>", true, false),
            ("<a><p>A</p> </a>", "<a><p>A</p></a>", true, false),
            (
                "<my-widget><p>A</p></my-widget>B",
                "<my-widget><p>A</p></my-widget>B",
                true,
                false,
            ),
            // Elsewhere at the end of a parent it is still omitted.
            ("<div><p>A</p></div>", "<div><p>A</div>", true, false),
            // The <p> end tag stays when text follows it, since omitting it
            // would move that text inside the paragraph.
            ("<p>A</p>B", "<p>A</p>B", true, false),
            (
                "<p>A</p>B<div>C</div>",
                "<p>A</p>B<div>C</div>",
                true,
                false,
            ),
            // Whitespace the minifier drops is not content, so it still omits.
            ("<p>A</p> <div>C</div>", "<p>A<div>C</div>", true, false),
            // A preserved comment is content; a dropped one is not.
            (
                "<p>A</p><!--x--><div>C</div>",
                "<p>A</p><!--x--><div>C</div>",
                true,
                true,
            ),
            (
                "<p>A</p><!--x--><div>C</div>",
                "<p>A<div>C</div>",
                true,
                false,
            ),
            // The same rule for the other optional end tags: a tag that
            // does not close the element keeps its end tag.
            (
                "<ul><li>A</li><div>B</div></ul>",
                "<ul><li>A</li><div>B</div></ul>",
                true,
                false,
            ),
            (
                "<ul><li>A</li><span>B</span></ul>",
                "<ul><li>A</li><span>B</span></ul>",
                true,
                false,
            ),
            (
                "<dl><dt>A</dt><p>B</p></dl>",
                "<dl><dt>A</dt><p>B</dl>",
                true,
                false,
            ),
            // A comment that is kept is content too.
            (
                "<ul><li>A</li><!--x--><li>B</li></ul>",
                "<ul><li>A</li><!--x--><li>B</ul>",
                true,
                true,
            ),
            (
                "<ul><li>A</li><!--x--><li>B</li></ul>",
                "<ul><li>A<li>B</ul>",
                true,
                false,
            ),
            // Where the element is followed by one of its own, the tag is
            // still omitted.
            (
                "<ul><li>A</li><li>B</li></ul>",
                "<ul><li>A<li>B</ul>",
                true,
                false,
            ),
            (
                "<dl><dt>A</dt><dd>B</dd></dl>",
                "<dl><dt>A<dd>B</dl>",
                true,
                false,
            ),
            (
                "<table><thead><tr><th>A</th></tr></thead><tbody><tr><td>B</td></tr></tbody></table>",
                "<table><thead><tr><th>A<tbody><tr><td>B</table>",
                true,
                false,
            ),
        ] {
            let mut w = vec![];
            let mut minifier = Minifier::new(&mut w);
            minifier
                .omit_doctype(true)
                .collapse_whitespace(collapse_whitespace)
                .preserve_comments(preserve_comments);
            minifier.minify(&mut input.as_bytes()).unwrap();

            let s = str::from_utf8(&w).unwrap();

            assert_eq!(expected, s);
        }
    }

    #[test]
    fn test_unquoted_attribute_values_escape_markup() {
        for &(input, expected) in &[
            // A raw `&` would start a character reference on the next parse:
            // the value `x&amp;y` would come back as `x&y`.
            (
                r#"<a href="x&amp;amp;y">x</a>"#,
                "<a href=x&#38;amp;y>x</a>",
            ),
            // A raw `<` or `>` would break the unquoted value and the tag.
            (
                r#"<a title="a&lt;b&gt;c">x</a>"#,
                "<a title=a&lt;b&gt;c>x</a>",
            ),
        ] {
            let mut w = vec![];
            let mut minifier = Minifier::new(&mut w);
            minifier.omit_doctype(true);
            minifier.minify(&mut input.as_bytes()).unwrap();

            let s = str::from_utf8(&w).unwrap();

            assert_eq!(expected, s);
        }
    }
}
