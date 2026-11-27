import { describe, expect, it } from 'vitest'
import { balancedLayout } from './useBalancedGrid'

const opts = { min: 100, max: 400, gap: 10, label: 30 }

describe('balancedLayout', () => {
  it('lays six prizes 3×2 on a wide space and 2×3 on a tall one', () => {
    expect(balancedLayout(6, 900, 700, opts)).toMatchObject({ columns: 3, rows: 2 })
    expect(balancedLayout(6, 500, 1200, opts)).toMatchObject({ columns: 2, rows: 3 })
  })

  it('keeps rows even: 7 across room for 5 is 4 + 3, not 5 + 2', () => {
    expect(balancedLayout(7, 560, 100, opts)).toMatchObject({ columns: 4, rows: 2 })
  })
})
