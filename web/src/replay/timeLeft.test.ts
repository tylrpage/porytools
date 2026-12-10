// The estimated time left while a goal runs (timeLeft.ts): the time taken over the share
// finished, nothing until the share means something, rounded.
import { describe, expect, it } from 'vitest'
import { elapsed, timeLeft } from './timeLeft.ts'

const at = (share: number, seconds: number) => ({ share, at: seconds * 1000 })

describe('timeLeft', () => {
  it('says nothing before a share is reported or while it is small', () => {
    expect(timeLeft(0, undefined, 1000)).toBeUndefined()
    expect(timeLeft(0, at(0.04, 2), 2000)).toBeUndefined()
  })

  it('divides the time taken by the share finished', () => {
    // 20% in 10 s: 50 s in all, 40 s left.
    expect(timeLeft(0, at(0.2, 10), 10_000)).toBe('about 40 s left')
    // Counted down to the time now.
    expect(timeLeft(0, at(0.2, 10), 22_000)).toBe('about 30 s left')
  })

  it('rounds to 5 s under a minute, to minutes above, and a few seconds at the end', () => {
    expect(timeLeft(0, at(0.5, 3), 3000)).toBe('a few seconds left')
    expect(timeLeft(0, at(0.5, 23), 23_000)).toBe('about 25 s left')
    expect(timeLeft(0, at(0.5, 70), 70_000)).toBe('about a minute left')
    expect(timeLeft(0, at(0.1, 20), 20_000)).toBe('about 3 min left')
    // Past the estimate: still a few seconds, never a negative time.
    expect(timeLeft(0, at(0.5, 10), 30_000)).toBe('a few seconds left')
  })

  it('says long waits in minutes, then hours (M6b 47: the cap is only a safety limit)', () => {
    // 5% in 3 min: an hour in all, 57 min left.
    expect(timeLeft(0, at(0.05, 180), 180_000)).toBe('about 57 min left')
    // 5% in 4 min: 80 min in all, 76 min left, an hour and more said in hours.
    expect(timeLeft(0, at(0.05, 240), 240_000)).toBe('about an hour left')
    // 10% in 12 min: 2 h in all, 108 min left.
    expect(timeLeft(0, at(0.1, 720), 720_000)).toBe('about 2 h left')
    // 5% in 30 min: 10 h in all.
    expect(timeLeft(0, at(0.05, 1800), 1_800_000)).toBe('about 10 h left')
  })
})

describe('elapsed', () => {
  it('counts seconds, then minutes and seconds, then hours and minutes', () => {
    expect(elapsed(0)).toBe('0s')
    expect(elapsed(59_999)).toBe('59s')
    expect(elapsed(60_000)).toBe('1m 00s')
    expect(elapsed(754_000)).toBe('12m 34s')
    expect(elapsed(3_600_000)).toBe('1h 00m')
    expect(elapsed(7_530_000)).toBe('2h 05m')
  })
})
