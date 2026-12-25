//! `#[derive(Behaviour)]`: reads the fields of a script while it compiles,
//! because Rust has no reflection at run time.

use proc_macro::{Delimiter, Group, Span, TokenStream, TokenTree};

/// The types that the Inspector can show. Other public fields are left out.
const SHOWN_TYPES: [&str; 7] = ["i32", "f32", "bool", "Vec3", "String", "ObjectRef", "Ref"];

struct Script {
    name: String,
    shown: Vec<String>,
    /// Stops the compiler when a field is another script instead of a `Ref` to it.
    checks: TokenStream,
}

/// Makes a struct a script. Its public fields show in the Inspector and are saved.
/// `#[hide]` leaves a public field out, and `#[show]` adds a private one.
#[proc_macro_derive(Behaviour, attributes(hide, show))]
pub fn derive_behaviour(input: TokenStream) -> TokenStream {
    let script = match read_struct(input) {
        Ok(script) => script,
        Err(reason) => return parse(&format!("compile_error!({reason:?});")),
    };
    let Script { name, shown, checks } = script;
    let mut code = if shown.is_empty() {
        parse(&format!("::VOID::behaviour!({name});"))
    } else {
        parse(&format!("::VOID::behaviour!({name}: {});", shown.join(", ")))
    };
    code.extend(checks);
    code
}

fn parse(code: &str) -> TokenStream {
    code.parse().expect("the code above is valid")
}

fn script_check(field: &str, type_path: &str, span: Span) -> TokenStream {
    let script = type_path.rsplit("::").next().unwrap_or(type_path);
    let message = format!(
        "to use the {script} of another object, write `{field}: Ref<{script}>` and drag the object on it"
    );
    let code = parse(&format!(
        "const _: () = {{
            use ::VOID::component::NotAScript as _;
            assert!(!::VOID::component::ScriptCheck::<{type_path}>::IS_SCRIPT, {message:?});
        }};"
    ));
    // the error is at the line of the field
    move_to(code, Span::call_site().located_at(span))
}

fn move_to(code: TokenStream, span: Span) -> TokenStream {
    let move_token = |mut token: TokenTree| {
        if let TokenTree::Group(group) = &token {
            token = Group::new(group.delimiter(), move_to(group.stream(), span)).into();
        }
        token.set_span(span);
        token
    };
    code.into_iter().map(move_token).collect()
}

fn read_struct(input: TokenStream) -> Result<Script, &'static str> {
    let mut tokens = input.into_iter();
    let is_struct =
        |token: TokenTree| matches!(&token, TokenTree::Ident(i) if i.to_string() == "struct");
    if !tokens.any(is_struct) {
        return Err("a script must be a struct");
    }
    let Some(TokenTree::Ident(name)) = tokens.next() else {
        return Err("a script needs a name");
    };
    let (shown, checks) = match tokens.next() {
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
            read_fields(group.stream())
        }
        Some(TokenTree::Punct(end)) if end.as_char() == ';' => Default::default(),
        _ => return Err("a script must have named fields and no generic types"),
    };
    Ok(Script { name: name.to_string(), shown, checks })
}

fn read_fields(fields: TokenStream) -> (Vec<String>, TokenStream) {
    let mut shown = Vec::new();
    let mut checks = TokenStream::new();
    let mut tokens = fields.into_iter().peekable();
    while tokens.peek().is_some() {
        let (mut hide, mut show, mut public) = (false, false, false);
        let mut name = String::new();
        while let Some(token) = tokens.next() {
            match token {
                TokenTree::Punct(sign) if sign.as_char() == '#' => {
                    let attribute = tokens.next().map(|t| t.to_string()).unwrap_or_default();
                    let attribute = attribute.trim_matches(['[', ']', ' ']);
                    hide |= attribute == "hide";
                    show |= attribute == "show";
                }
                TokenTree::Punct(sign) if sign.as_char() == ':' => break,
                TokenTree::Ident(ident) if ident.to_string() == "pub" => public = true,
                TokenTree::Ident(ident) => name = ident.to_string(),
                // pub(crate) is only for the code
                TokenTree::Group(_) => public = false,
                _ => {}
            }
        }

        // the last word of the path, such as Vec3 of glam::Vec3
        let mut type_name = String::new();
        // all of it, None when it is more than a path
        let mut type_path = Some(String::new());
        let mut type_span = Span::call_site();
        let mut depth = 0;
        let mut last = ' ';
        for token in tokens.by_ref() {
            match &token {
                TokenTree::Punct(sign) if depth == 0 && sign.as_char() == ',' => {}
                TokenTree::Punct(sign) if sign.as_char() != ':' => type_path = None,
                TokenTree::Group(_) | TokenTree::Literal(_) => type_path = None,
                _ => {
                    type_span = token.span();
                    if let Some(path) = &mut type_path {
                        path.push_str(&token.to_string());
                    }
                }
            }
            match token {
                TokenTree::Punct(sign) => {
                    match sign.as_char() {
                        '<' => depth += 1,
                        // not the arrow of `fn() -> f32`
                        '>' if last != '-' => depth -= 1,
                        ',' if depth == 0 => break,
                        _ => {}
                    }
                    last = sign.as_char();
                }
                TokenTree::Ident(ident) if depth == 0 => type_name = ident.to_string(),
                // a list or a tuple
                TokenTree::Group(_) if depth == 0 => type_name.clear(),
                _ => {}
            }
        }
        let known = SHOWN_TYPES.contains(&type_name.as_str());
        if !known && (show || public) && !hide && type_name != "Self" {
            let path = type_path.unwrap_or_default();
            if !path.is_empty() {
                checks.extend(script_check(&name, &path, type_span));
            }
        }
        if show || (public && !hide && known) {
            shown.push(name);
        }
    }
    (shown, checks)
}
