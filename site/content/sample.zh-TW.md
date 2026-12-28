# 圖片快取改版提案

把縮圖的產生時間從**上傳時**改到**第一次被看到時**，上傳就不用再等。

> [!NOTE]
> 這是範例文件，直接改掉或貼上你自己的內容。

## 流程

```mermaid
flowchart LR
    A[瀏覽器] --> B{快取有嗎}
    B -- 有 --> C[直接回傳]
    B -- 沒有 --> D[產生縮圖]
    D --> E[寫入快取]
    E --> C
```

## 估算

命中率 $h$、產生一張縮圖要 $t$ 毫秒時，平均多等的時間是：

$$
\bar{t} = (1 - h) \times t
$$

| 命中率 | 平均多等 | 評估 |
| ---: | ---: | --- |
| 50% | 90 ms | ❌ 使用者會察覺 |
| 90% | 18 ms | ⚠️ 勉強可以 |
| 99% | 1.8 ms | ✅ 幾乎沒有差別 |

## 程式碼

```python
def thumbnail(key: str, width: int) -> bytes:
    """沒有快取才產生。"""
    if cached := cache.get((key, width)):
        return cached
    image = resize(storage.read(key), width)
    cache.set((key, width), image)
    return image
```

## 待辦

- [x] 量測目前的上傳時間
- [ ] 決定快取保留多久[^1]
- [ ] 舊縮圖搬移計畫

[^1]: 先抓 30 天，上線後再依命中率調整。
