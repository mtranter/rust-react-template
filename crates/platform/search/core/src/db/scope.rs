use crate::application::Visible;
use app_authz::{Filter, Value};
use sqlx::{Postgres, QueryBuilder};

/// What the caller may see, as a condition on `e`: per Module's resource, the filter its
/// policies plan, over the attributes its mapper copied into `scope_attrs` (ADR 0040), and
/// nothing of an App the org hides (ADR 0052). Every value is bound.
pub fn push_visible(sql: &mut QueryBuilder<Postgres>, visible: &[Visible]) {
    sql.push("(NOT e.app = ANY(coalesce((SELECT hidden FROM search.hidden_apps WHERE key = 'org'), '{}')) AND (");
    for (i, v) in visible.iter().enumerate() {
        if i > 0 {
            sql.push(" OR ");
        }
        sql.push("(e.scope_resource = ")
            .push_bind(v.resource)
            .push(" AND e.scope_action = ")
            .push_bind(v.action)
            .push(" AND ");
        push_filter(sql, &v.filter, false);
        sql.push(")");
    }
    sql.push("))");
}

/// As `app_db::push_scope`, with `negated` pushing the negation so `NOT` never meets a `NULL`.
fn push_filter(sql: &mut QueryBuilder<Postgres>, filter: &Filter, negated: bool) {
    match filter {
        Filter::True => {
            sql.push(if negated { "FALSE" } else { "TRUE" });
        }
        Filter::False => {
            sql.push(if negated { "TRUE" } else { "FALSE" });
        }
        Filter::Eq(attr, value) => push_compare(sql, attr, value, negated),
        Filter::Ne(attr, value) => push_compare(sql, attr, value, !negated),
        Filter::In(attr, values) => {
            let any = Filter::Any(
                values
                    .iter()
                    .map(|v| Filter::Eq(attr.clone(), v.clone()))
                    .collect(),
            );
            push_filter(sql, &any, negated);
        }
        Filter::All(fs) => push_joined(sql, fs, negated, if negated { "OR" } else { "AND" }),
        Filter::Any(fs) => push_joined(sql, fs, negated, if negated { "AND" } else { "OR" }),
        Filter::None(fs) => push_joined(sql, fs, !negated, if negated { "OR" } else { "AND" }),
    }
}

fn push_joined(
    sql: &mut QueryBuilder<Postgres>,
    filters: &[Filter],
    negated: bool,
    operator: &str,
) {
    if filters.is_empty() {
        sql.push(if operator == "AND" { "TRUE" } else { "FALSE" });
        return;
    }
    sql.push("(");
    for (i, f) in filters.iter().enumerate() {
        if i > 0 {
            sql.push(format_args!(" {operator} "));
        }
        push_filter(sql, f, negated);
    }
    sql.push(")");
}

/// An attribute the mapper didn't copy is `NULL`, which equals nothing, as `Filter::matches`
/// treats a missing one.
fn push_compare(sql: &mut QueryBuilder<Postgres>, attr: &str, value: &Value, negated: bool) {
    sql.push("(e.scope_attrs ->> ")
        .push_bind(attr.to_owned())
        .push(")");
    let text = match value {
        Value::Null => {
            sql.push(if negated { " IS NOT NULL" } else { " IS NULL" });
            return;
        }
        Value::String(s) => s.clone(),
        Value::Integer(i) => i.to_string(),
        Value::Boolean(b) => b.to_string(),
    };
    sql.push(if negated { " IS DISTINCT FROM " } else { " = " })
        .push_bind(text);
}
