// Work in integer cents. A tab-separated paste is fully validated before any write.
function units(value) {
  if (!/^\d+$/.test(value) || +value < 1 || +value > 9999) throw Error("Units must be 1 to 9999.");
  return Number(value);
}
function cents(value) {
  const m = /^\$?(\d+)(?:\.(\d{1,2}))?$/.exec(value);
  if (!m) throw Error("Use nonnegative freight amounts with up to two decimal places.");
  const n = Number(m[1]) * 100 + Number((m[2] || "").padEnd(2,"0"));
  if (n > 2000000000) throw Error("Freight exceeds $20,000,000.");
  return n;
}
export function parsePaste(text, range, rows) {
  if (!range) throw Error("Select a starting cell first.");
  if (text.length > 10000) throw Error("Paste up to one page at a time.");
  let values = text.replaceAll("\r","").replace(/\n$/,"").split("\n").map(line=>line.split("\t"));
  if (values.some(line=>line.length !== values[0].length)) throw Error("Paste a rectangular selection.");
  if (values.length === 1 && values[0].length === 1) {
    values = Array.from({length:range.bottom-range.top+1}, () =>
      Array(range.right-range.left+1).fill(values[0][0]));
  }
  if (range.top + values.length > rows.length) throw Error("Paste must fit within this page.");
  return values.map((line,i) => {
    const {id, units:count, cents:amount} = rows[i+range.top];
    const change = { id, units:count, cents:amount };
    for (const [j, value] of line.entries()) {
      const col = range.columns[j+range.left];
      if (col === "units") change.units = units(value.trim());
      else if (col === "charge") change.cents = cents(value.trim());
      else throw Error("Only Units and Freight are editable.");
    }
    return change;
  });
}

export function history() {
  const undo=[], redo=[];
  const flags = () => ({undo:undo.length>0, redo:redo.length>0});
  function entry(rows, changes) {
    const before = [], after = [], expected = {};
    for (const change of changes) {
      const prior = rows.find(r=>r.id===change.id);
      if (!prior) throw Error("The page changed. Select the rows again.");
      const {id, units, cents, version} = prior;
      before.push({id,units,cents});
      after.push(change);
      expected[id]=version;
    }
    // A remotely edited version breaks the local chain for that shipment.
    for (const {id} of before) {
      const previous=undo.findLast(item=>Object.hasOwn(item.expected,id));
      if(previous && previous.expected[id]!==expected[id]) clear();
    }
    return {before, after, expected};
  }
  async function run(which, item, send) {
    const from = which==="undo" ? undo : redo;
    const to = which==="undo" ? redo : undo;
    const record = item ?? from.at(-1);
    if (!record) return;
    const changes = which==="undo" ? record.before : record.after;
    const result = await send(changes.map(c=>({...c,version:record.expected[c.id]})));
    if (item) redo.length=0;
    else from.pop();
    record.expected=result.versions;
    // Advance only the adjacent version we ourselves just replaced. Keep remote changes stale.
    for (const change of changes) {
      for (let i=from.length-1;i>=0;i--) {
        const earlier = from[i];
        if (Object.hasOwn(earlier.expected,change.id)) {
          earlier.expected[change.id] = result.versions[change.id];
          break;
        }
      }
    }
    to.push(record);
    if(to.length>50) to.shift();
    return result;
  }
  function clear() { undo.length=0;redo.length=0; }
  return { flags, entry, run, clear };
}
