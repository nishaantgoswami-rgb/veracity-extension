use serde_json::{json, Map, Number, Value};
use tracing::warn;
use typedb_driver::{
    answer::{ConceptDocument, ConceptRow, JSON},
    concept::Concept,
};

pub struct QueryRow {
    data: Value,
}

impl QueryRow {
    pub fn from_row(row: &ConceptRow) -> Self {
        let data = concept_row_to_json(row);
        Self { data }
    }

    pub fn from_document(doc: ConceptDocument) -> Self {
        let json_val: JSON = doc.into_json();
        let data = json_to_value(&json_val);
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

fn concept_row_to_json(row: &ConceptRow) -> Value {
    let column_names = row.get_column_names();
    let mut map = Map::new();

    for col_name in column_names {
        if let Ok(Some(concept)) = row.get(col_name) {
            if let Some(value) = concept_to_value(concept) {
                map.insert(col_name.to_string(), value);
            }
        }
    }

    Value::Object(map)
}

fn concept_to_value(concept: &Concept) -> Option<Value> {
    match concept {
        Concept::Entity(e) => {
            let label = e.type_().map(|t| t.label()).unwrap_or("unknown");
            Some(json!({ "type": "entity", "label": label }))
        }
        Concept::Relation(r) => {
            let label = r.type_().map(|t| t.label()).unwrap_or("unknown");
            Some(json!({ "type": "relation", "label": label }))
        }
        Concept::Attribute(a) => {
            let value = &a.value;
            Some(value_to_json(value))
        }
        Concept::EntityType(t) => Some(json!({ "type": "entity_type", "label": t.label() })),
        Concept::RelationType(t) => Some(json!({ "type": "relation_type", "label": t.label() })),
        Concept::AttributeType(t) => Some(json!({ "type": "attribute_type", "label": t.label() })),
        Concept::Value(v) => Some(value_to_json(v)),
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
        Integer(i) => json!(*i),
        Double(d) => json!(*d),
        String(s) => json!(s.clone()),
        Date(d) => json!(d.to_string()),
        Datetime(dt) => json!(dt.to_string()),
        DatetimeTZ(dt) => json!(dt.to_string()),
        Decimal(d) => json!(d.to_string()),
        Duration(d) => json!(d.to_string()),
        Struct(s, type_name) => json!({ "struct": s.to_string(), "type": type_name }),
    }
}

fn json_to_value(json: &JSON) -> Value {
    match json {
        JSON::String(s) => Value::String(s.to_string()),
        JSON::Number(n) => {
            if let Ok(i) = n.to_string().parse::<i64>() {
                Value::Number(i.into())
            } else if let Ok(f) = n.to_string().parse::<f64>() {
                Number::from_f64(f)
                    .map(Value::Number)
                    .unwrap_or(Value::Null)
            } else {
                Value::Null
            }
        }
        JSON::Boolean(b) => Value::Bool(*b),
        JSON::Array(arr) => Value::Array(arr.iter().map(json_to_value).collect()),
        JSON::Object(obj) => {
            let mut map = Map::new();
            for (k, v) in obj.iter() {
                map.insert(k.to_string(), json_to_value(v));
            }
            Value::Object(map)
        }
        JSON::Null => Value::Null,
    }
}
