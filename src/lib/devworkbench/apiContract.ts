//! C3 接口契约双向 diff —— 前端 TS interface 与后端 Rust struct 字段对齐检查。
//!
//! 只解析结构体字段(名称/类型/可选性),不做完整语法分析:
//! - 字段名按 camelCase ↔ snake_case 归一后比较
//! - `Option<T>` / `T | null` / `?` 统一视为可选
//! - 只报告两侧同名结构体的差异,未配对的结构体不制造噪音

export interface FieldSig {
  name: string;
  /** 原始名称(用于展示后端 rename 后的真实字段) */
  raw: string;
  type: string;
  optional: boolean;
}

export interface StructSig {
  name: string;
  file: string;
  fields: FieldSig[];
}

export type DiffKind =
  | 'missing-in-backend'
  | 'missing-in-frontend'
  | 'type-mismatch'
  | 'optional-mismatch';

export interface ContractDiff {
  struct: string;
  kind: DiffKind;
  field: string;
  detail: string;
}

const TS_INTERFACE = /export\s+interface\s+(\w+)\s*(?:extends[^{]+)?\{([\s\S]*?)\n\}/g;
const RUST_STRUCT = /(?:pub\s+)?struct\s+(\w+)\s*\{([\s\S]*?)\n\}/g;

function stripTsComments(body: string): string {
  return body.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
}

/** 解析 `export interface X { ... }`;忽略方法签名与嵌套对象。 */
export function parseTsStructs(src: string, file: string): StructSig[] {
  const out: StructSig[] = [];
  for (const m of src.matchAll(TS_INTERFACE)) {
    const fields: FieldSig[] = [];
    for (const line of stripTsComments(m[2]).split(/\r?\n/)) {
      const f = line.match(/^\s*(\w+)(\?)?\s*:\s*([^;]+);?/);
      if (!f) continue;
      const type = f[3].trim().replace(/\s*\|\s*(null|undefined)$/, '');
      fields.push({
        name: normName(f[1]),
        raw: f[1],
        type,
        optional: Boolean(f[2]) || /\bnull\b|\bundefined\b/.test(f[3]),
      });
    }
    out.push({ name: m[1], file, fields });
  }
  return out;
}

/** 解析 Rust struct,支持 `#[serde(rename = "...")]` 与 `Option<T>`。 */
export function parseRustStructs(src: string, file: string): StructSig[] {
  const out: StructSig[] = [];
  for (const m of src.matchAll(RUST_STRUCT)) {
    const body = m[2]
      .replace(/\/\*[\s\S]*?\*\//g, '')
      .replace(/\/\/.*$/gm, '');
    const fields: FieldSig[] = [];
    let rename: string | null = null;
    for (const line of body.split(/\r?\n/)) {
      const attr = line.match(/^\s*#\[serde\(rename\s*=\s*"([^"]+)"/);
      if (attr) {
        rename = attr[1];
        continue;
      }
      const f = line.match(/^\s*(?:pub\s+)?(\w+)\s*:\s*(.+?),?\s*$/);
      if (!f) continue;
      const rawType = f[2].replace(/,$/, '').trim();
      const opt = rawType.match(/^Option\s*<(.+)>$/);
      const name = rename ?? f[1];
      fields.push({
        name: normName(name),
        raw: name,
        type: opt ? opt[1] : rawType,
        optional: Boolean(opt) || rawType.startsWith('Option<'),
      });
      rename = null;
    }
    out.push({ name: m[1], file, fields });
  }
  return out;
}

function normName(name: string): string {
  return name.replace(/_/g, '').toLowerCase();
}

function normType(type: string): string {
  let t = type.trim().replace(/\s+/g, '').replace(/^(crate|std|alloc)::/g, '');
  const opt = t.match(/^Option<(.+)>$/);
  if (opt) t = opt[1];
  const vec = t.match(/^Vec<(.+)>$/);
  if (vec) return `${normType(vec[1])}[]`;
  const byMap: Record<string, string> = {
    String: 'string',
    str: 'string',
    bool: 'boolean',
    i8: 'number',
    i16: 'number',
    i32: 'number',
    i64: 'number',
    u8: 'number',
    u16: 'number',
    u32: 'number',
    u64: 'number',
    usize: 'number',
    isize: 'number',
    f32: 'number',
    f64: 'number',
    Value: 'unknown',
  };
  if (byMap[t]) return byMap[t];
  if (t === 'string' || t === 'number' || t === 'boolean' || t === 'unknown') return t;
  if (t.endsWith('[]')) return `${normType(t.slice(0, -2))}[]`;
  return t;
}

function looseEqual(a: string, b: string): boolean {
  const x = normType(a);
  const y = normType(b);
  return x === y;
}

/** 双向 diff:只比较同名结构体(大小写不敏感)。 */
export function diffContracts(front: StructSig[], back: StructSig[]): ContractDiff[] {
  const backByName = new Map(back.map((s) => [s.name.toLowerCase(), s]));
  const diffs: ContractDiff[] = [];
  for (const ts of front) {
    const rs = backByName.get(ts.name.toLowerCase());
    if (!rs) continue;
    const rsFields = new Map(rs.fields.map((f) => [f.name, f]));
    const tsFields = new Map(ts.fields.map((f) => [f.name, f]));
    for (const f of ts.fields) {
      const r = rsFields.get(f.name);
      if (!r) {
        diffs.push({
          struct: ts.name,
          kind: 'missing-in-backend',
          field: f.raw,
          detail: `前端有 ${f.raw},后端 ${rs.name} 缺该字段`,
        });
        continue;
      }
      if (!looseEqual(f.type, r.type)) {
        diffs.push({
          struct: ts.name,
          kind: 'type-mismatch',
          field: f.raw,
          detail: `类型不一致:前端 ${f.type} / 后端 ${r.type}`,
        });
      }
      if (f.optional !== r.optional) {
        diffs.push({
          struct: ts.name,
          kind: 'optional-mismatch',
          field: f.raw,
          detail: `可选性不一致:前端 ${f.optional ? '可选' : '必填'} / 后端 ${
            r.optional ? 'Option' : '必填'
          }`,
        });
      }
    }
    for (const r of rs.fields) {
      if (!tsFields.has(r.name)) {
        diffs.push({
          struct: rs.name,
          kind: 'missing-in-frontend',
          field: r.raw,
          detail: `后端有 ${r.raw},前端 ${ts.name} 缺该字段`,
        });
      }
    }
  }
  return diffs;
}
