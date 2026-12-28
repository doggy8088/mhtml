# Proposal: create thumbnails on demand

Create a thumbnail **the first time someone looks at it** instead of **at upload time**, so uploads no longer wait.

> [!NOTE]
> This is a sample document. Edit it, or paste your own over it.

## Flow

```mermaid
flowchart LR
    A[Browser] --> B{In the cache?}
    B -- yes --> C[Send it]
    B -- no --> D[Create thumbnail]
    D --> E[Store it]
    E --> C
```

## Estimate

With a hit rate of $h$ and $t$ milliseconds to create one thumbnail, the average extra wait is:

$$
\bar{t} = (1 - h) \times t
$$

| Hit rate | Extra wait | Verdict |
| ---: | ---: | --- |
| 50% | 90 ms | ❌ People will notice |
| 90% | 18 ms | ⚠️ Acceptable |
| 99% | 1.8 ms | ✅ Hardly any difference |

## Code

```python
def thumbnail(key: str, width: int) -> bytes:
    """Create it only when it is not cached."""
    if cached := cache.get((key, width)):
        return cached
    image = resize(storage.read(key), width)
    cache.set((key, width), image)
    return image
```

## To do

- [x] Measure how long uploads take today
- [ ] Decide how long to keep thumbnails[^1]
- [ ] Plan the move of the old ones

[^1]: Start with 30 days, then adjust to the hit rate.
