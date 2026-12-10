// The estimated time left while a goal runs (timeLeft.ts): the time taken over the share
// finished, nothing until the share means something, rounded.
import { describe, expect, it } from 'vitest'
import { timeLeft } from './timeLeft.ts'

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
})
