// Reads a shell line as far as the guard needs it: the simple commands in it, each as its words. Quotes and escapes are honoured, so text in
// a commit message is one word and never looks like a command. Redirections and here-documents are left out. Variables and substitutions
// are not evaluated.
export function commands(source) {
  const line = withoutHereDocuments(source.replace(/\\\r?\n/g, ' '));
  const found = [];
  let words = [];
  let word = null; // null: between words; '' is a word too (an empty pair of quotes)
  let skipNext = false; // the word after a redirection is a file
  const endWord = () => {
    if (word === null) return;
    if (skipNext) skipNext = false;
    else words.push(word);
    word = null;
  };
  const endCommand = () => {
    endWord();
    skipNext = false;
    if (words.length) found.push(words);
    words = [];
  };
  for (let i = 0; i < line.length; i++) {
    const c = line[i];
    if (c === "'") {
      const end = line.indexOf("'", i + 1);
      const stop = end < 0 ? line.length : end;
      word = (word ?? '') + line.slice(i + 1, stop);
      i = stop;
    } else if (c === '"') {
      word ??= '';
      for (i++; i < line.length && line[i] !== '"'; i++) {
        if (line[i] === '\\' && /["\\$`]/.test(line[i + 1] ?? '')) i++;
        word += line[i];
      }
    } else if (c === '\\') {
      word = (word ?? '') + (line[++i] ?? '');
    } else if (c === '>' || c === '<') {
      if (word !== null && /^\d+$/.test(word)) word = null; // the 2 of 2>
      endWord();
      while (/[<>&|]/.test(line[i + 1] ?? '')) i++;
      skipNext = true;
    } else if (c === '&' && line[i + 1] === '>') {
      endWord(); // &> file
    } else if (/[;&|()\n`]/.test(c)) {
      endCommand();
    } else if (/\s/.test(c)) {
      endWord();
    } else if (c === '#' && word === null) {
      while (i + 1 < line.length && line[i + 1] !== '\n') i++;
    } else {
      word = (word ?? '') + c;
    }
  }
  endCommand();
  return found.map(withoutPrefix).filter((w) => w.length > 0);
}

function withoutHereDocuments(source) {
  const kept = [];
  const waiting = [];
  for (const line of source.split('\n')) {
    if (waiting.length) {
      if (line.trim() === waiting[0]) waiting.shift();
      continue;
    }
    kept.push(line);
    for (const m of line.matchAll(/(?<!<)<<-?\s*(['"]?)([A-Za-z_]\w*)\1/g)) waiting.push(m[2]);
  }
  return kept.join('\n');
}

// programs that only run another one, with those of their options that take a word of their own
const RUNNERS = { time: [], command: [], exec: ['-a'], nohup: [], env: ['-u', '--unset', '-C', '--chdir'], sudo: ['-u', '-g'], npx: ['-p', '--package'], timeout: ['-s', '--signal', '-k', '--kill-after'] };

// what may stand before the program: braces, keywords, assignments and the runners above
function withoutPrefix(words) {
  let at = 0;
  while (at < words.length) {
    const word = words[at];
    if (/^[A-Za-z_]\w*=/.test(word) || /^(\{|\}|!|if|then|else|do|while|until)$/.test(word)) at++;
    else if (Object.hasOwn(RUNNERS, word)) {
      for (at++; words[at]?.startsWith('-'); at++) if (RUNNERS[word].includes(words[at])) at++;
      if (word === 'timeout') at++; // how long
    } else break;
  }
  return words.slice(at);
}
