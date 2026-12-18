#!/usr/bin/env bash
# Raw-color guard: components read tokens only. Fails on hex, rgb()/hsl()/etc. and named
# colors in ui/kit/components/ and skins/*/components/. Token files (tokens*.css) are exempt.
# Then runs the token contrast check (AA) when the repo has one. Usage: rawcolor.sh [root]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cd "${1:-$here/..}"
fail=0
dirs=(); for d in ui/kit/components skins/*/components; do [ -d "$d" ] && dirs+=("$d"); done
names='aliceblue|antiquewhite|aqua|aquamarine|azure|beige|bisque|black|blanchedalmond|blue|blueviolet|brown|burlywood|cadetblue|chartreuse|chocolate|coral|cornflowerblue|cornsilk|crimson|cyan|darkblue|darkcyan|darkgoldenrod|darkgray|darkgreen|darkgrey|darkkhaki|darkmagenta|darkolivegreen|darkorange|darkorchid|darkred|darksalmon|darkseagreen|darkslateblue|darkslategray|darkturquoise|darkviolet|deeppink|deepskyblue|dimgray|dodgerblue|firebrick|floralwhite|forestgreen|fuchsia|gainsboro|ghostwhite|gold|goldenrod|gray|green|greenyellow|grey|honeydew|hotpink|indianred|indigo|ivory|khaki|lavender|lavenderblush|lawngreen|lemonchiffon|lightblue|lightcoral|lightcyan|lightgray|lightgreen|lightgrey|lightpink|lightsalmon|lightseagreen|lightskyblue|lightslategray|lightsteelblue|lightyellow|lime|limegreen|linen|magenta|maroon|mediumaquamarine|mediumblue|mediumorchid|mediumpurple|mediumseagreen|mediumslateblue|mediumspringgreen|mediumturquoise|mediumvioletred|midnightblue|mintcream|mistyrose|moccasin|navajowhite|navy|oldlace|olive|olivedrab|orange|orangered|orchid|palegoldenrod|palegreen|paleturquoise|palevioletred|papayawhip|peachpuff|peru|pink|plum|powderblue|purple|rebeccapurple|red|rosybrown|royalblue|saddlebrown|salmon|sandybrown|seagreen|seashell|sienna|silver|skyblue|slateblue|slategray|slategrey|snow|springgreen|steelblue|tan|teal|thistle|tomato|turquoise|violet|wheat|white|whitesmoke|yellow|yellowgreen'
hex='#[0-9a-fA-F]{3,8}([^0-9a-zA-Z_-]|$)'
fn='(rgba?|hsla?|hwb|lab|lch|oklab|oklch|color|color-mix)[[:space:]]*\('
nm="(^|[[:space:]:,(=\"'])($names)([^0-9a-zA-Z_-]|\$)"
if [ "${#dirs[@]}" -gt 0 ]; then
  while IFS= read -r f; do
    case "$(basename "$f")" in tokens*.css) continue ;; esac
    if grep -nEi -e "$fn" -e "$nm" "$f" | sed "s|^|rawcolor: $f:|" | grep .; then fail=1; fi
    if grep -nE -e "$hex" "$f" | sed "s|^|rawcolor: $f:|" | grep .; then fail=1; fi
  done < <(find "${dirs[@]}" -type f \( -name '*.css' -o -name '*.html' -o -name '*.svg' \
    -o -name '*.js' -o -name '*.ts' -o -name '*.svelte' -o -name '*.j2' \) 2>/dev/null)
fi
c="$here/../ui/kit/tokens/contrast.sh"
if [ -x "$c" ] && ls skins/*/tokens.css >/dev/null 2>&1; then
  "$c" skins/*/tokens.css || fail=1
fi
[ "$fail" = 0 ] && echo "rawcolor: ok"
exit "$fail"
