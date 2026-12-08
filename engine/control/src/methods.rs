//! Methods every program offers the same way: logs, errors and events.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use telemetry::{Catalog, CatalogEntry, StoreStats, TailQuery, TailResult, Telemetry};

use crate::events::{EventFeed, PollParams, PollResult, SubscribeParams, Subscribed};
use crate::router::Router;
use crate::rpc::RpcError;

/// `log.tail`, `errors.list`, `errors.explain` and `log.stats` on the given telemetry.
pub fn mount_telemetry<C: 'static>(router: &mut Router<C>, telemetry: &Telemetry) {
    let t = telemetry.clone();
    router.typed("log.tail", "Newest log entries; filter by min_level, system, code, firm, tick_from, tick_to, after_seq, contains, limit.", move |_, q: TailQuery| -> Result<TailResult, RpcError> {
        Ok(t.tail(&q))
    });
    let t = telemetry.clone();
    router.typed(
        "errors.list",
        "All errors and rule violations since start; same filters as log.tail.",
        move |_, q: TailQuery| -> Result<TailResult, RpcError> { Ok(t.errors(&q)) },
    );
    let t = telemetry.clone();
    router.typed(
        "log.stats",
        "Counters of the log store: entries, errors, warnings, unknown codes, write failures.",
        move |_, _: Empty| -> Result<StoreStats, RpcError> { Ok(t.store().stats()) },
    );
    router.typed(
        "errors.explain",
        "Catalog entry for one code, or the whole catalog without params.",
        |_, p: ExplainParams| -> Result<Vec<CatalogEntry>, RpcError> {
            let catalog = Catalog::builtin();
            match p.code {
                None => Ok(catalog.entries().to_vec()),
                Some(code) => catalog
                    .get(&code)
                    .map(|entry| vec![entry.clone()])
                    .ok_or_else(|| {
                        RpcError::invalid_params(format!("{code} is not in the catalog"))
                    }),
            }
        },
    );
}

/// Access to the program's event feed.
pub trait HasEvents {
    fn events(&mut self) -> &mut EventFeed;
}

/// `events.subscribe`, `events.poll`, `events.unsubscribe`.
pub fn mount_events<C: HasEvents + 'static>(router: &mut Router<C>) {
    router
        .typed(
            "events.subscribe",
            "Subscribe to events by pattern (parcel.*, vehicle.arrived, *) and optionally firm.",
            |ctx: &mut C, p: SubscribeParams| -> Result<Subscribed, RpcError> {
                ctx.events().subscribe(p)
            },
        )
        .typed(
            "events.poll",
            "Take waiting events of a subscription; reports dropped ones as missed.",
            |ctx: &mut C, p: PollParams| -> Result<PollResult, RpcError> { ctx.events().poll(p) },
        )
        .typed(
            "events.unsubscribe",
            "End a subscription.",
            |ctx: &mut C, p: Unsubscribe| -> Result<Value, RpcError> {
                ctx.events()
                    .unsubscribe(p.subscription)
                    .map(|()| Value::Bool(true))
            },
        );
}

/// Params of methods without params.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ExplainParams {
    pub code: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unsubscribe {
    pub subscription: u64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use telemetry::Config;

    struct Host {
        feed: EventFeed,
    }

    impl HasEvents for Host {
        fn events(&mut self) -> &mut EventFeed {
            &mut self.feed
        }
    }

    #[test]
    fn telemetry_and_event_methods() {
        let telemetry = Telemetry::new(Config::memory("pp-test"));
        let mut router = Router::new();
        mount_telemetry(&mut router, &telemetry);
        mount_events(&mut router);
        let mut host = Host {
            feed: EventFeed::default(),
        };

        let explain = router
            .call(&mut host, "errors.explain", json!({"code": "E-RPC-0003"}))
            .unwrap();
        assert_eq!(explain[0]["system"], "rpc");
        let err = router
            .call(&mut host, "errors.explain", json!({"code": "E-X-0000"}))
            .unwrap_err();
        assert_eq!(err.error_code(), Some("E-RPC-0004"));
        let tail = router
            .call(&mut host, "log.tail", json!({"min_level": "error"}))
            .unwrap();
        assert_eq!(tail["entries"], json!([]));
        let err = router
            .call(&mut host, "log.tail", json!({"levle": "error"}))
            .unwrap_err();
        assert_eq!(
            err.error_code(),
            Some("E-RPC-0004"),
            "typos in filters are reported"
        );

        let sub = router
            .call(
                &mut host,
                "events.subscribe",
                json!({"events": ["parcel.*"]}),
            )
            .unwrap();
        host.feed.publish(5, "parcel.created", json!({"parcel": 1}));
        let polled = router
            .call(
                &mut host,
                "events.poll",
                json!({"subscription": sub["subscription"]}),
            )
            .unwrap();
        assert_eq!(polled["events"][0]["tick"], 5);
        assert_eq!(
            router.call(&mut host, "events.unsubscribe", sub).unwrap(),
            true
        );
    }
}
