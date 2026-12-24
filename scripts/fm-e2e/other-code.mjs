// A QR code that is no invitation (the text https://example.org/speisekarte), for the checks of the scanner: a row of squares per number.
export const OTHER_CODE = { side: 29, rows: [
  '1fdda67f', '104bf941', '1756ca5d', '1752745d', '174ea45d', '1051c341', '1fd5557f', '15dc00',
  'af832ed', '1f1595c9', '25f525a', '1ba2f6c6', '14ee3860', '1a828fa8', '469a5c3', '119efb21',
  '16e7eba3', '532f4e7', '116e74ab', '6058a20', '1679b1f6', '1f4b13', '1fde915e', '105df117',
  '174819fa', '1758f3dd', '174c4b1d', '1052b9e2', '1fc0c992',
] };

/** Runs in the page: the squares of a code as the path of an SVG picture, with the margin a reader needs. Answers the path and its side. */
export const codePath = ({ side, rows }) => {
  const dark = (x, y) => (BigInt(`0x${rows[y]}`) >> BigInt(side - 1 - x)) & 1n;
  let path = '';
  for (let y = 0; y < side; y++) for (let x = 0; x < side; x++) if (dark(x, y)) path += `M${x + 4} ${y + 4}h1v1h-1z`;
  return { path, side: side + 8 };
};
