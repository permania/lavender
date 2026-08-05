use serde::{
    Deserializer,
    de::{Error, IntoDeserializer, MapAccess, SeqAccess},
};

use crate::types::Value;

struct SeqAccesser {
    iter: std::vec::IntoIter<Value>,
}

struct MapAccesser {
    iter: indexmap::map::IntoIter<String, Value>,
    value: Option<Value>,
}

impl<'de> SeqAccess<'de> for SeqAccesser {
    type Error = WhirlDeserializeError;

    fn next_element_seed<T>(&mut self, seed: T) -> Result<Option<T::Value>, Self::Error>
    where
        T: serde::de::DeserializeSeed<'de>,
    {
        self.iter.next().map(|v| seed.deserialize(v)).transpose()
    }
}

impl<'de> MapAccess<'de> for MapAccesser {
    type Error = WhirlDeserializeError;

    fn next_key_seed<K>(&mut self, seed: K) -> Result<Option<K::Value>, Self::Error>
    where
        K: serde::de::DeserializeSeed<'de>,
    {
        match self.iter.next() {
            Some((k, v)) => {
                self.value = Some(v);
                seed.deserialize(Value::from(k)).map(Some)
            }
            None => Ok(None),
        }
    }

    fn next_value_seed<V>(&mut self, seed: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::DeserializeSeed<'de>,
    {
        seed.deserialize(self.value.take().unwrap())
    }
}

#[derive(Debug)]
pub struct WhirlDeserializeError(String);

impl std::fmt::Display for WhirlDeserializeError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for WhirlDeserializeError {}

impl serde::de::Error for WhirlDeserializeError {
    fn custom<T: std::fmt::Display>(msg: T) -> Self {
        WhirlDeserializeError(msg.to_string())
    }
}

impl<'de> Deserializer<'de> for Value {
    type Error = WhirlDeserializeError;

    fn deserialize_any<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        match self {
            Value::Number(n) => match n.fract() {
                0.0 => {
                    if n >= 0.0 {
                        visitor.visit_u64(n as u64)
                    } else {
                        visitor.visit_i64(n as i64)
                    }
                }

                _ => visitor.visit_f64(n),
            },
            Value::String(s) => visitor.visit_string(s),
            Value::Bool(b) => visitor.visit_bool(b),
            Value::List(v) => visitor.visit_seq(SeqAccesser {
                iter: v.into_iter(),
            }),
            Value::Record(m) => visitor.visit_map(MapAccesser {
                iter: m.into_iter(),
                value: None,
            }),
        }
    }

    serde::forward_to_deserialize_any! [ i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 bool str string identifier char tuple seq map bytes byte_buf unit unit_struct newtype_struct struct tuple_struct ignored_any ];

    fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        visitor.visit_some(self)
    }

    fn deserialize_enum<V>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error>
    where
        V: serde::de::Visitor<'de>,
    {
        match self {
            Value::String(s) => visitor.visit_enum(s.into_deserializer()),

            _ => Err(WhirlDeserializeError("expected enum variant name".into())),
        }
    }
}

mod tests {
    use indexmap::IndexMap;
    use serde::Deserialize;

    use super::*;

    #[test]
    fn deserializes_string() {
        let value = Value::String("hello".to_string());

        let result = String::deserialize(value).unwrap();

        assert_eq!(result, "hello");
    }

    #[test]
    fn deserializes_bool() {
        let value = Value::Bool(true);

        let result = bool::deserialize(value).unwrap();

        assert!(result);
    }

    #[test]
    fn deserializes_u64() {
        let value = Value::Number(42.0);

        let result = u64::deserialize(value).unwrap();

        assert_eq!(result, 42);
    }

    #[test]
    fn deserializes_i64() {
        let value = Value::Number(-42.0);

        let result = i64::deserialize(value).unwrap();

        assert_eq!(result, -42);
    }

    #[test]
    fn deserializes_f64() {
        let value = Value::Number(3.14);

        let result = f64::deserialize(value).unwrap();

        assert_eq!(result, 3.14);
    }

    #[test]
    fn deserializes_vec() {
        let value = Value::List(vec![
            Value::Number(1.0),
            Value::Number(2.0),
            Value::Number(3.0),
        ]);

        let result = Vec::<u64>::deserialize(value).unwrap();

        assert_eq!(result, vec![1, 2, 3]);
    }

    #[derive(Debug, PartialEq, Deserialize)]
    struct User {
        name: String,
        age: u64,
    }

    #[test]
    fn deserializes_struct() {
        let mut map = IndexMap::new();
        map.insert("name".into(), Value::String("Alice".into()));
        map.insert("age".into(), Value::Number(42.0));

        let value = Value::Record(map);

        let result = User::deserialize(value).unwrap();

        assert_eq!(
            result,
            User {
                name: "Alice".into(),
                age: 42,
            }
        );
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Config {
        name: String,
        description: Option<String>,
    }

    #[test]
    fn deserializes_missing_option_as_none() {
        let value = Value::Record(IndexMap::from([(
            "name".to_string(),
            Value::String("my-project".to_string()),
        )]));

        let result = Config::deserialize(value).unwrap();

        assert_eq!(
            result,
            Config {
                name: "my-project".to_string(),
                description: None,
            }
        );
    }

    #[test]
    fn deserializes_present_option_as_some() {
        let value = Value::Record(IndexMap::from([
            ("name".to_string(), Value::String("my-project".to_string())),
            (
                "description".to_string(),
                Value::String("a project".to_string()),
            ),
        ]));

        let result = Config::deserialize(value).unwrap();

        assert_eq!(
            result,
            Config {
                name: "my-project".to_string(),
                description: Some("a project".to_string()),
            }
        );
    }

    #[derive(Debug, Deserialize, PartialEq)]
    enum Mode {
        Debug,
        Release,
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Config2 {
        mode: Mode,
    }

    #[test]
    fn deserializes_enum() {
        let value = Value::Record(IndexMap::from([(
            "mode".to_string(),
            Value::String("Debug".to_string()),
        )]));

        let result = Config2::deserialize(value).unwrap();

        assert_eq!(result, Config2 { mode: Mode::Debug });
    }

    #[derive(Debug, Deserialize, PartialEq)]
    struct Point {
        point: (i64, i64),
    }

    #[test]
    fn deserializes_tuple() {
        let value = Value::Record(IndexMap::from([(
            "point".to_string(),
            Value::List(vec![Value::Number(1.0), Value::Number(2.0)]),
        )]));

        let result = Point::deserialize(value).unwrap();

        assert_eq!(result, Point { point: (1, 2) });
    }
}
