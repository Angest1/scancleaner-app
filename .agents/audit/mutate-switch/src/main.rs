//! Source instrumenter used by `../mutate-switch.py` (TST-01.23).
//! Every mutant is compiled into the crate behind `crate::mutsw::on(N)`, so one build serves them all.
//! Usage: mutate-switch <mutants.tsv> <excluded.txt> <ranges.txt|-> <src root> <relative file>...
//! `ranges.txt` holds `file<TAB>first<TAB>last` changed lines; with `-` every line is eligible.
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use syn::{
    spanned::Spanned,
    visit::{self, Visit},
    *,
};

type Ranges = HashMap<String, Vec<(usize, usize)>>;

struct Instrumenter<'a> {
    src: &'a str,
    lines: Vec<usize>,
    inserts: Vec<(usize, String)>,
    count: &'a mut u32,
    out: &'a mut String,
    file: &'a str,
    excluded: &'a HashSet<String>,
    ranges: Option<&'a Ranges>,
    functions: Vec<String>,
}

impl Instrumenter<'_> {
    fn offset(&self, at: proc_macro2::LineColumn) -> usize {
        let start = self.lines[at.line - 1];
        start + self.src[start..].chars().take(at.column).map(char::len_utf8).sum::<usize>()
    }
    fn range(&self, s: proc_macro2::Span) -> (usize, usize) {
        (self.offset(s.start()), self.offset(s.end()))
    }
    fn text(&self, s: proc_macro2::Span) -> String {
        let (a, b) = self.range(s);
        self.src[a..b].to_string()
    }
    /// Registers a mutant unless it is excluded (does not compile) or lies outside the changed lines.
    fn mutant(&mut self, s: proc_macro2::Span, scope: proc_macro2::Span, what: &str) -> Option<u32> {
        if let Some(r) = self.ranges {
            let (a, b) = (scope.start().line, scope.end().line);
            if !r.get(self.file).is_some_and(|v| v.iter().any(|(x, y)| *x <= b && a <= *y)) {
                return None;
            }
        }
        let key = format!("{}:{}:{}:{}", self.file, s.start().line, s.start().column + 1, what);
        if self.excluded.contains(&key) {
            return None;
        }
        *self.count += 1;
        let f = self.functions.last().cloned().unwrap_or_default();
        writeln!(self.out, "{}\t{}\t{}", self.count, key, f).unwrap();
        Some(*self.count)
    }
    fn insert(&mut self, at: usize, text: String) {
        self.inserts.push((at, text));
    }
    fn function(&mut self, sig: &Signature, body: &Block) {
        if sig.constness.is_some() {
            return;
        }
        let values = match &sig.output {
            ReturnType::Default => vec!["()".to_string()],
            ReturnType::Type(_, t) => return_values(t),
        };
        self.functions.push(sig.ident.to_string());
        let scope = sig.span().join(body.span()).unwrap_or(body.span());
        let mut s = String::new();
        for v in values {
            if let Some(n) = self.mutant(sig.ident.span(), scope, &format!("fn {} -> {}", sig.ident, v)) {
                write!(s, " if crate::mutsw::on({n}) {{ return {v}; }} ").unwrap();
            }
        }
        let p = self.range(body.span()).0 + 1;
        self.insert(p, s);
        visit::visit_block(self, body);
        self.functions.pop();
    }
}

fn return_values(t: &Type) -> Vec<String> {
    let s = quote::quote!(#t).to_string().replace(' ', "");
    let v: &[&str] = match s.as_str() {
        "bool" => &["true", "false"],
        "String" => &["String::new()", "\"xyzzy\".to_string()"],
        "&str" | "&'staticstr" => &["\"\"", "\"xyzzy\""],
        "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => &["0", "1"],
        "f32" | "f64" => &["0.0", "1.0"],
        "Decimal" => &["Decimal::ZERO", "Decimal::ONE"],
        "()" => &["()"],
        "Response" => &["Default::default()"],
        _ => &[],
    };
    if !v.is_empty() {
        return v.iter().map(|x| x.to_string()).collect();
    }
    if s.starts_with("Option<") {
        return vec!["None".into()];
    }
    if s.starts_with("Vec<") {
        return vec!["Vec::new()".into()];
    }
    if let Type::Path(p) = t {
        let last = p.path.segments.last().unwrap();
        if last.ident == "Result" {
            if let PathArguments::AngleBracketed(a) = &last.arguments {
                if let Some(GenericArgument::Type(inner)) = a.args.first() {
                    return return_values(inner).into_iter().map(|x| format!("Ok({x})")).collect();
                }
            }
        }
    }
    vec![]
}

fn is_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|a| {
        let s = quote::quote!(#a).to_string().replace(' ', "");
        s.contains("cfg(test)") || s.contains("test]") || s.contains("::test(")
    })
}

fn has_let(e: &Expr) -> bool {
    match e {
        Expr::Let(_) => true,
        Expr::Binary(b) => has_let(&b.left) || has_let(&b.right),
        Expr::Paren(p) => has_let(&p.expr),
        _ => false,
    }
}

impl<'ast> Visit<'ast> for Instrumenter<'_> {
    fn visit_item_mod(&mut self, i: &'ast ItemMod) {
        if !is_test(&i.attrs) {
            visit::visit_item_mod(self, i)
        }
    }
    // Constant contexts cannot call the switch.
    fn visit_item_const(&mut self, _: &'ast ItemConst) {}
    fn visit_item_static(&mut self, _: &'ast ItemStatic) {}
    fn visit_impl_item_const(&mut self, _: &'ast ImplItemConst) {}
    fn visit_trait_item_const(&mut self, _: &'ast TraitItemConst) {}
    fn visit_item_enum(&mut self, _: &'ast ItemEnum) {}
    fn visit_expr_const(&mut self, _: &'ast ExprConst) {}
    fn visit_type(&mut self, _: &'ast Type) {}
    fn visit_generic_argument(&mut self, _: &'ast GenericArgument) {}
    fn visit_pat(&mut self, _: &'ast Pat) {}
    fn visit_expr_repeat(&mut self, _: &'ast ExprRepeat) {}
    fn visit_item_fn(&mut self, i: &'ast ItemFn) {
        if !is_test(&i.attrs) {
            self.function(&i.sig, &i.block)
        }
    }
    fn visit_impl_item_fn(&mut self, i: &'ast ImplItemFn) {
        if !is_test(&i.attrs) {
            self.function(&i.sig, &i.block)
        }
    }
    fn visit_trait_item_fn(&mut self, i: &'ast TraitItemFn) {
        if let Some(body) = &i.default {
            self.function(&i.sig, body)
        }
    }
    fn visit_expr_binary(&mut self, b: &'ast ExprBinary) {
        let (l, r) = (&*b.left, &*b.right);
        if !has_let(l) && !has_let(r) {
            use BinOp::*;
            let alternatives: &[&str] = match b.op {
                And(_) => &["||"],
                Or(_) => &["&&"],
                Eq(_) => &["!="],
                Ne(_) => &["=="],
                Lt(_) => &["<=", ">"],
                Le(_) => &["<", ">"],
                Gt(_) => &[">=", "<"],
                Ge(_) => &[">", "<"],
                Add(_) => &["-"],
                Sub(_) => &["+"],
                Mul(_) => &["/"],
                Div(_) => &["*"],
                Rem(_) => &["/"],
                _ => &[],
            };
            let (start, end) = self.range(b.span());
            let (lt, rt, op) = (self.text(l.span()), self.text(r.span()), self.text(b.op.span()));
            let mut s = String::from("(");
            for alt in alternatives {
                if let Some(n) = self.mutant(b.op.span(), b.span(), &format!("{op} -> {alt}")) {
                    write!(s, "if crate::mutsw::on({n}) {{ ({lt}) {alt} ({rt}) }} else ").unwrap();
                }
            }
            if s.len() > 1 {
                s.push_str("{ ");
                self.insert(start, s);
                visit::visit_expr_binary(self, b);
                self.insert(end, " })".into());
                return;
            }
        }
        visit::visit_expr_binary(self, b);
    }
    fn visit_expr_assign(&mut self, a: &'ast ExprAssign) {
        self.visit_expr(&a.right)
    }
    fn visit_expr_unary(&mut self, u: &'ast ExprUnary) {
        if matches!(u.op, UnOp::Not(_)) {
            if let Some(n) = self.mutant(u.span(), u.span(), "delete !") {
                let (start, end) = self.range(u.span());
                let t = self.text(u.expr.span());
                self.insert(start, format!("(if crate::mutsw::on({n}) {{ {t} }} else {{ "));
                visit::visit_expr_unary(self, u);
                self.insert(end, " })".into());
                return;
            }
        }
        visit::visit_expr_unary(self, u);
    }
    fn visit_expr_match(&mut self, m: &'ast ExprMatch) {
        let wildcard = m.arms.last().is_some_and(|a| matches!(a.pat, Pat::Wild(_)) && a.guard.is_none());
        if !wildcard {
            return visit::visit_expr_match(self, m);
        }
        self.visit_expr(&m.expr);
        for a in &m.arms[..m.arms.len() - 1] {
            let pattern = self.text(a.pat.span()).split_whitespace().collect::<Vec<_>>().join(" ");
            let n = self.mutant(a.pat.span(), a.span(), &format!("delete arm {pattern}"));
            match (&a.guard, n) {
                (None, Some(n)) => {
                    let p = self.range(a.pat.span()).1;
                    self.insert(p, format!(" if !crate::mutsw::on({n})"));
                }
                (Some((_, g)), Some(n)) => {
                    let (x, y) = self.range(g.span());
                    self.insert(x, format!("!crate::mutsw::on({n}) && ("));
                    self.visit_expr(g);
                    self.insert(y, ")".into());
                }
                (Some((_, g)), None) => self.visit_expr(g),
                (None, None) => {}
            }
            self.visit_expr(&a.body);
        }
        self.visit_expr(&m.arms.last().unwrap().body);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 6 {
        eprintln!("usage: mutate-switch <mutants.tsv> <excluded.txt> <ranges.txt|-> <src root> <file>...");
        std::process::exit(2);
    }
    let excluded: HashSet<String> =
        std::fs::read_to_string(&args[2]).unwrap_or_default().lines().map(String::from).collect();
    let ranges: Option<Ranges> = (args[3] != "-").then(|| {
        let mut map = Ranges::new();
        for l in std::fs::read_to_string(&args[3]).expect("ranges file").lines() {
            let p: Vec<&str> = l.split('\t').collect();
            map.entry(p[0].to_string()).or_default().push((p[1].parse().unwrap(), p[2].parse().unwrap()));
        }
        map
    });
    let (mut count, mut out) = (0, String::new());
    for file in &args[5..] {
        let path = format!("{}/{}", args[4], file);
        let src = std::fs::read_to_string(&path).expect(file).replace("\r\n", "\n");
        let ast = parse_file(&src).expect(file);
        let mut lines = vec![0];
        lines.extend(src.match_indices('\n').map(|(i, _)| i + 1));
        let mut v = Instrumenter {
            src: &src,
            lines,
            inserts: vec![],
            count: &mut count,
            out: &mut out,
            file,
            excluded: &excluded,
            ranges: ranges.as_ref(),
            functions: vec![],
        };
        v.visit_file(&ast);
        // At one position the closing text goes first; the sort is stable, so nesting order is kept.
        let mut inserts = std::mem::take(&mut v.inserts);
        inserts.sort_by_key(|(at, t)| (*at, !t.starts_with(" })") && t != ")"));
        let (mut res, mut done) = (String::new(), 0);
        for (at, t) in &inserts {
            res.push_str(&src[done..*at]);
            res.push_str(t);
            done = *at;
        }
        res.push_str(&src[done..]);
        std::fs::write(&path, res).unwrap();
    }
    std::fs::write(&args[1], out).unwrap();
}
