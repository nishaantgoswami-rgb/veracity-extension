use serde_json::{json, Value};
use tracing::warn;
use typedb_driver::answer::Answer;

pub struct QueryRow {
    data: Value,
}

impl QueryRow {
    pub fn from(answer: Answer) -> Self {
        let data = concept_to_json(&answer);
        Self { data }
    }

    pub fn get_string(&self, key: &str) -> Option<String> {
        self.data
            .get(key)
            .and_then(|v| v.as_str().map(String::from))
    }

    pub fn get_i64(&self, key: &str) -> Option<i64> {
        self.data.get(key).and_then(|v| v.as_i64())
    }

    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.data.get(key).and_then(|v| v.as_f64())
    }

    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.data.get(key).and_then(|v| v.as_bool())
    }

    pub fn to_json(&self) -> &Value {
        &self.data
    }
}

pub struct QueryResult {
    pub rows: Vec<QueryRow>,
}

impl QueryResult {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }
}

fn concept_to_json(answer: &Answer) -> Value {
    match answer {
        Answer::ConceptMap(cm) => {
            let mut map = serde_json::Map::new();
            for (var, concept) in cm.concepts() {
                let var_name = var.name();
                if let Some(concept) = concept {
                    if let Some(value) = concept_to_value(concept) {
                        map.insert(var_name.to_string(), value);
                    }
                }
            }
            Value::Object(map)
        }
        Answer::Group(group) => {
            json!({ "group": "group" })
        }
        Answer::Value(value) => value_to_json(value),
        _ => {
            warn!("Unhandled answer type: {:?}", answer);
            Value::Null
        }
    }
}

fn concept_to_value(concept: &typedb_driver::concept::Concept) -> Option<Value> {
    use typedb_driver::concept::Concept::*;

    match concept {
        Entity(e) => Some(json!({ "type": "entity", "label": e.type_label().ok() })),
        Relation(r) => Some(json!({ "type": "relation", "label": r.type_label().ok() })),
        Attribute(a) => {
            let value = a.value.clone();
            Some(value_to_json(&value))
        }
        Type(t) => Some(json!({ "type": "type", "label": t.label().ok() })),
        _ => {
            warn!("Unhandled concept type");
            None
        }
    }
}

fn value_to_json(value: &typedb_driver::concept::Value) -> Value {
    use typedb_driver::concept::Value::*;

    match value {
        Boolean(b) => json!(*b),
        Long(l) => json!(*l),
        Double(d) => json!(*d),
        String(s) => json!(s.clone()),
        Datetime(dt) => json!(dt.to_string()),
        Decimal(_) => {
            warn!("Unhandled value type: Decimal");
            Value::Null
        }
        DatetimeTZ(_) => {
            warn!("Unhandled value type: DatetimeTZ");
            Value::Null
        }
        Duration(_) => {
            warn!("Unhandled value type: Duration");
            Value::Null
        }
        Struct(_) => {
            warn!("Unhandled value type: Struct");
            Value::Null
        }
    }
}
