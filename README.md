# Polymarket BTC 5m Hedging Bot (Rust)

Этот проект — рабочий каркас бота для рынка BTC 5-минутных прогнозов на Polymarket.

## Что делает стратегия

Стратегия строит **синтетический арбитраж**:

- Покупаем `YES` и `NO` одного и того же рынка.
- Если выполнено условие:

\[
P_{yes} + P_{no} + fees < 1
\]

то для каждой захеджированной пары гарантированная выплата в экспирацию равна `1`, а закупочная стоимость меньше `1`.

### Модель в коде

1. **Edge (ожидаемая арбитражная маржа)**

\[
edge = 1 - mid_{yes} - mid_{no} - 2\cdot fee
\]

Открытие новой пары только если `edge > min_edge_per_share`.

2. **Краткосрочный предиктор (10 секунд)**

- Momentum: `mid_now - mid_baseline`
- Orderbook imbalance: `(bid_size - ask_size)/(bid_size + ask_size)`
- Давление синтетического спреда: `(mid_yes + mid_no - 1)`

Скоринг (логистическая модель):

\[
score_{yes} = 6m_{yes} + 1.5imb_{yes} - 2spread\_pressure
\]
\[
score_{no} = 6m_{no} + 1.5imb_{no} - 2spread\_pressure
\]

\[
P(up)=\sigma(score)
\]

3. **Логика входа**

- Если `P_yes_up > 0.57`, сначала покупаем `YES` (ожидаем рост), затем хеджируем `NO`.
- Если `P_no_up > 0.57`, наоборот.
- Хедж исполняется только если актуальный `synthetic_cost = ask_primary + ask_hedge + 2*fee < 1 - min_edge`.

4. **Risk management**

- Ограничение по общему объему (`max_total_shares`)
- Ограничение по незахеджированному дисбалансу (`max_unhedged_shares`)
- Принудительный хедж при достижении 80% порога дисбаланса.

## Режимы работы

- `--mode paper` (по умолчанию): безопасный режим, без отправки реальных ордеров.
- `--mode live`: отправка ордеров в CLOB API (требуются API ключи).

> Важно: На реальном рынке не существует абсолютной гарантии прибыли из-за latency, частичного исполнения, проскальзывания, лимитов ликвидности и инфраструктурных рисков.

## Быстрый старт

```bash
cp .env.example .env
cargo run -- --mode paper
```

Пример live-запуска:

```bash
POLYMARKET_API_KEY=... \
POLYMARKET_API_SECRET=... \
POLYMARKET_API_PASSPHRASE=... \
cargo run -- --mode live --order-size 10 --min-edge-per-share 0.006
```

## Полезные параметры

- `--prediction-horizon-sec 10`
- `--order-size 20`
- `--min-edge-per-share 0.005`
- `--taker-fee 0.002`
- `--max-total-shares 200`
- `--max-unhedged-shares 50`
- `--poll-interval-sec 3`
- `--max-market-seconds-to-expiry 120`

## Ограничения

Polymarket API может эволюционировать (форматы/эндпоинты/подписи ордеров). Перед live-режимом:

1. Проверьте актуальные CLOB требования по подписи ордеров.
2. Прогоните бот в paper-режиме.
3. Добавьте алерты/логирование/аварийное отключение.
