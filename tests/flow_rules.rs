//! Rules about async code, conditions, flags and sibling entries.

mod common;

use common::*;
use serde_json::{Value, json};

fn rules_with(source: &str, overrides: Value) -> Vec<&'static str> {
    let found = check_with(source, "a.dart", &overrides);
    found.iter().map(|found| found.rule).collect()
}

#[test]
fn nested_await_spans_the_outer_call_and_the_deepest_argument() {
    let source = "await save(\n  await load(\n    await readId(),\n  ),\n);";
    assert_eq!(found(&check(source)), [("nested-await", 3, 1, 3)]);
    assert!(rules_with(source, json!({ "nested-await": 3 })).is_empty());
    assert!(rules_with(source, json!({ "nested-await": false })).is_empty());
}

#[test]
fn sequential_work_and_deferred_callbacks_stay_quiet() {
    for source in [
        "await refresh(); await notify();",
        "for (final item in items) { await persist(item); }",
        "await retry(() async => await save());",
        "await withLock(async () => { await save(); });",
        "await Future.forEach(items, (item) async { await save(item); });",
        "await Promise.all(items.map(async item => await save(item)));",
        "final ready = await check() && await confirm();",
        "const label = \"await save(await load())\"; // await a().then(b)",
        "await load();\nother.then(parse);",
        "await load()\nother.then(parse)",
        "await pending\nother.then(parse)",
        "final same = await load() == other.then(parse);",
        "await for (final item in items) { show(item); }\nother.then(parse);",
        "try { return await read(); } finally { await close(); }",
    ] {
        assert!(rules(source).is_empty(), "{source}");
    }
}

#[test]
fn async_styles_and_groups_report_only_the_relevant_rule() {
    for (source, rule) in [
        ("await load()\n  .then<int>(parse);", "mixed-async-style"),
        (
            "await Promise.all([await a(), await b()]);",
            "await-in-batch",
        ),
        (
            "await Future.wait([await a(), await b()]);",
            "await-in-batch",
        ),
        (
            "items.forEach((item) async => save(item));",
            "async-for-each",
        ),
        (
            "read().then(parse).then(save).catchError(fail);",
            "async-chain",
        ),
        ("send(await a(), await b());", "async-argument-soup"),
        (
            "send(await a(), () async => await b(), await c());",
            "async-argument-soup",
        ),
    ] {
        assert_eq!(rules(source), [rule], "{source}");
    }
}

#[test]
fn awaited_arguments_count_once_per_sibling_and_replace_nested_await() {
    let source = "await connect<User>(
  id: await readId(),
  // token: await fake(),
  token: await readToken() ?? await fallback(),
  name: await readName(),
);";
    assert_eq!(found(&check(source)), [("async-argument-soup", 3, 1, 6)]);
    for limit in [json!(3), json!(false)] {
        assert_eq!(
            rules_with(source, json!({ "async-argument-soup": limit })),
            ["nested-await"]
        );
    }
    assert_eq!(
        rules_with(source, json!({ "nested-await": false })),
        ["async-argument-soup"]
    );
    let deeper = "await send(await get(await id()), await b());";
    assert_eq!(rules(deeper), ["async-argument-soup", "nested-await"]);
}

#[test]
fn callbacks_records_and_other_calls_are_not_sibling_arguments() {
    for source in [
        "send(await id(), () async => await token());",
        "send(async () => await id(), async () => await token());",
        "send(await id(), async () => { await token(); });",
        "send(await id() ?? await fallback());",
        "send(await id(), \"await token()\");",
        "send(first(await id()), second(await token()));",
        "return (await id(), await token());",
        "final ids = [await first(), await second()];",
    ] {
        assert!(rules(source).is_empty(), "{source}");
    }
}

#[test]
fn async_for_each_covers_the_whole_call_in_dart_and_javascript() {
    let each = |source: &str| only(&["async-for-each"], source);
    for source in [
        "items.forEach(async item => save(item));",
        "items.forEach(async ({ id }) => {\n  await save(id);\n});",
        "items.forEach(async function saveItem(item) { await save(item); });",
        "items.forEach(\n  (Item item) async { await save(item); }\n);",
    ] {
        let rows = source.lines().count();
        assert_eq!(each(source), [("async-for-each", 1, 1, rows)], "{source}");
    }
    for source in [
        "Future.forEach(items, (x) async => save(x));",
        "items.forEach((x) { schedule(() async => save(x)); });",
        "items.forEach(async => save(async));",
        "items.forEach(async);",
        "// items.forEach(async x => save(x));",
    ] {
        assert!(each(source).is_empty(), "{source}");
    }
}

#[test]
fn batches_count_only_immediate_awaits() {
    let batch = |source: &str| only(&["await-in-batch"], source);
    let source = "await Future.wait<List<T>>([
  await foo(), /* ] */
  ...items.map((x) async => await save(x)),
  await bar(),
], eagerError: true);";
    assert_eq!(batch(source), [("await-in-batch", 2, 1, 5)]);
    for source in [
        "await Promise.all([foo(), bar()]);",
        "Promise.all([async () => { await run(); }]);",
        "other.all([await foo()]);",
    ] {
        assert!(batch(source).is_empty(), "{source}");
    }
}

#[test]
fn continuation_chains_count_generics_and_stay_independent_when_nested() {
    let chain = |source: &str| only(&["async-chain"], source);
    let source = "load()
  .then(value => {
    log(')');
    return parse(value);
  })
  .then(save) // .catch(fake)
  .catch(recover)
  .finally(() => {
    cleanup();
  })";
    assert_eq!(chain(source), [("async-chain", 4, 2, 10)]);
    let generic = "load().then<Map<String, List<int?>>>(decode)
    /* .then(fake) */ .catchError(handle)
    .whenComplete(cleanup);";
    assert_eq!(chain(generic), [("async-chain", 3, 1, 3)]);
    let nested = "outer.then(() => {
    return inner.then(a).then(b).catch(c);
  }).catch(handle).finally(done);";
    assert_eq!(
        chain(nested),
        [("async-chain", 3, 1, 3), ("async-chain", 3, 2, 2)]
    );
    assert!(chain("outer.then(() => inner.then(a).then(b)).catch(c)").is_empty());
    assert!(
        chain("a.then(x).catch(y)\nb.then(z); c.then(f).map(g).then(h).finally(i);").is_empty()
    );
}

#[test]
fn null_noise_counts_operators_per_expression() {
    let noise = |source: &str| only(&["null-safety-noise"], source);
    let found = |count, first, last| [("null-safety-noise", count, first, last)];
    assert_eq!(noise("user?.names?[0]! ?? guest"), found(4, 1, 1));
    assert_eq!(noise("(user?.profile ?? guest)?.name!"), found(4, 1, 1));
    assert_eq!(noise("a?.b?.call(c?.d?.e)?.f?.g"), found(4, 1, 1));
    let title = "final title = user?.profile?.settings?.displayName
  ?? user?.profile?.name
  ?? user?.email
  ?? 'Guest';";
    assert_eq!(noise(title), found(9, 1, 4));
    for source in [
        "user?.names?[0] ?? guest",
        "return displayName ?? profile?.name ?? user?.email ?? 'Guest';",
        "String? title; Map<String?, int?>? titles;",
        "return !!ready && !busy && x != y && y !== z;",
        "show(a?.b?.c, d?.e?.f);",
        "ready ? a?.b?.c : d?.e?.f",
        "if (a?.x && b?.y && c?.z && d?.t) work();",
        "print('a?.b! ?? c?[0] ?? d'); // a ?? b ?? c ?? d ?? e",
    ] {
        assert!(noise(source).is_empty(), "{source}");
    }
}

#[test]
fn a_row_of_fallbacks_gets_one_warning() {
    let source = "return a ?? b ?? c ?? d ?? e;";
    assert_eq!(rules(source), ["null-safety-noise"]);
    let disabled = json!({ "null-safety-noise": false });
    assert_eq!(rules_with(source, disabled), ["dense-condition"]);
}

#[test]
fn flags_flipped_by_separate_checks_are_reported_once() {
    let flags = |source: &str| only(&["flag-driven-flow"], source);
    let inline = "var ok = true; if (a) { ok = false; } if (b) { ok = false; } if (ok) { go(); } if (ok) log();";
    assert_eq!(flags(inline), [("flag-driven-flow", 2, 1, 1)]);
    let wrapped = "function save() {
  let blocked: boolean = false
  if (check(
    value)) {
    log()
    blocked = true
  }
  if (other)
    blocked = true
  if (
    !blocked) saveNow()
}";
    assert_eq!(flags(wrapped), [("flag-driven-flow", 2, 2, 11)]);
}

#[test]
fn unrelated_writes_and_resets_are_not_flag_flow() {
    let strict = json!({ "flag-driven-flow": 0 });
    let flagged = |source: &str| rules_with(source, strict.clone()).contains(&"flag-driven-flow");
    assert!(flagged(
        "let ok = true; if (a) { ok = false; ok = false; } if (ok) go();"
    ));
    for body in [
        "if (a) state.ok = false;",
        "if (a) { let ok = other(); ok = false; }",
        "function nested() { if (a) ok = false; }",
        "/* if (a) ok = false; */ print(\"if (b) ok = false;\");",
        "if (a) ok = false; ok = true;",
        "if (a) ok = false || other;",
        "if (a) ok = true;",
    ] {
        assert!(
            !flagged(&format!("let ok = true; {body} if (ok) go();")),
            "{body}"
        );
    }
    assert!(!flagged(
        "var ok = valid(); if (a) ok = false; if (ok) go();"
    ));
    assert!(!flagged(
        "var ok = true; if (a) ok = false; if (other) go();"
    ));
}

const BODY: &str = "open();\nread();\nwrite();\nclose();";

#[test]
fn negative_branches_measure_code_rows_in_else() {
    let negative = |source: &str| only(&["negative-first-branch"], source);
    let source = format!("if (!ready) {{ warn(); }} else {{ {BODY} }}");
    assert_eq!(negative(&source), [("negative-first-branch", 4, 1, 4)]);
    let nested = "// if (!other) {
if (!user.isReady())
{
  warn();
  return;
}
else {
  print('}');
  /* } */
  if (active) {
    run();
  }
}";
    assert_eq!(negative(nested), [("negative-first-branch", 4, 2, 13)]);
    for condition in [
        "ready",
        "ready != null",
        "!ready === false",
        "!!ready",
        "!ready && active",
    ] {
        let source = format!("if ({condition}) {{ warn(); }} else {{ {BODY} }}");
        assert!(negative(&source).is_empty(), "{condition}");
    }
    for source in [
        format!("if (!ready) {{ log();\nwarn();\nreturn; }} else {{ {BODY} }}"),
        format!("if (!ready) {{ return; }}\n{BODY}"),
        format!("if (!ready) {{ return; }} else if (active) {{ {BODY} }}"),
    ] {
        assert!(negative(&source).is_empty(), "{source}");
    }
}

#[test]
fn negated_groups_need_another_negation_or_mixed_operators() {
    for (source, measure, last) in [
        ("if (!(isGuest || !hasAccess)) open();", 1, 1),
        ("if (!(a && b || c)) open();", 1, 1),
        ("if (!(a && (b || !c))) open();", 2, 1),
        ("if (!(mode != other && ready)) open();", 1, 1),
        ("final ok = !(isGuest ||\n    !hasAccess);", 1, 2),
    ] {
        let expected = [("negated-group", measure, 1, last)];
        assert_eq!(found(&check(source)), expected, "{source}");
    }
    for source in [
        "if (!(a && b)) return;",
        "if (!(a || b)) return;",
        "if (!(x is User)) return;",
        "assert(!(label != null && labelText != null));",
        "if (!check(a || !b)) return;",
        "callback!(a || !b);",
        "if (!(items.any((x) => !x.ok) || ready)) go();",
        "print('!(a || !b)'); // !(a || !b)",
    ] {
        assert!(rules(source).is_empty(), "{source}");
    }
}

#[test]
fn python_groups_use_words_for_the_same_rule() {
    let python = |source: &str| found(&check_with(source, "a.py", &Value::Null));
    let source = "if not (is_guest or not has_access):";
    assert_eq!(python(source), [("negated-group", 1, 1, 1)]);
    assert!(python("if not (a is not None and b):").is_empty());
}

fn broken(source: &str) -> Vec<(usize, String)> {
    check(source)
        .into_iter()
        .filter(|found| found.rule == "broken-pattern")
        .map(|found| {
            (
                found.line,
                found.message.split(" while").next().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn an_entry_using_a_sibling_field_is_reported_at_its_own_row() {
    for (source, line, message) in [
        (
            "Box(left: r.left, right: r.right, top: r.top, bottom: r.top);",
            1,
            "bottom uses top",
        ),
        (
            "User(\n  name: name ?? this.name,\n  email: email ?? this.email,\n  phone: phone ?? this.email,\n);",
            4,
            "phone uses email",
        ),
        (
            "a.left = b.left;\na.top = b.top;\na.right = b.left;",
            3,
            "right uses left",
        ),
        (
            "a.left = b.left\na.top = b.top\na.right = b.left",
            3,
            "right uses left",
        ),
        (
            "User(\n  firstName: json['first_name'] as String,\n  email: json['email'] as String?,\n  tags: json['email'] as List<String>,\n);",
            4,
            "tags uses email",
        ),
        (
            "return {\n  'name': name,\n  'email': email,\n  'phone': email,\n};",
            4,
            "phone uses email",
        ),
    ] {
        assert_eq!(broken(source), [(line, message.to_string())], "{source}");
    }
}

#[test]
fn consistent_explained_and_ambiguous_groups_are_deliberate() {
    for source in [
        "Box(left: r.left, right: r.right, top: r.top, bottom: r.bottom);",
        "Box(left: r.left, right: r.right, bottom: other.height);",
        "Box(width: size, height: size, color: color, child: child);",
        "Box(left: r.left, right: r.left);",
        "log('left: r.left, right: r.right, top: r.top, bottom: r.top');",
        "Box(\n  left: r.left,\n  right: r.right,\n  // Keep it square.\n  bottom: r.left,\n);",
        "Box(\n  left: r.left,\n  right: r.right,\n  bottom: r.left, // square\n);",
        "final tools = {'field': Kind.field, 'property': Kind.property, 'getter': Kind.property};",
        "n.readA = r.readA();\nn.readB = r.readB();\nn.writeA = r.readA();\nn.writeB = r.readB();",
    ] {
        assert!(broken(source).is_empty(), "{source}");
    }
}
