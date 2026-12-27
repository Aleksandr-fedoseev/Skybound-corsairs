"""Общие кирпичики движений куклы: ключи с ходом и волна."""
import math


def keys(t, *points):
    """Значение по ключам (время, значение[, ход]): "s" — плавно, "in" — разгон, "out" — торможение."""
    if t <= points[0][0]:
        return points[0][1]
    for p, q in zip(points, points[1:]):
        if t <= q[0]:
            k = (t - p[0]) / (q[0] - p[0])
            ease = q[2] if len(q) > 2 else "s"
            k = {"s": k * k * (3 - 2 * k), "in": k * k * k, "out": 1 - (1 - k) ** 3, "lin": k}[ease]
            return p[1] + (q[1] - p[1]) * k
    return points[-1][1]


def wave(t, cycles=1, lag=0.0):
    return math.sin(2 * math.pi * (t * cycles - lag))


def drag(path, t, lag=0.09):
    """Насколько тело ушло за последние `lag` секунд: на столько же отстают волосы, перо и полы плаща."""
    return path(t) - path(max(0.0, t - lag))


def spring(t, start, size, hz=3.2, fade=5.0):
    """Пружинка после толчка в `start`: качнулось и затихло."""
    return 0.0 if t < start else size * math.exp(-fade * (t - start)) * math.sin(2 * math.pi * hz * (t - start))
