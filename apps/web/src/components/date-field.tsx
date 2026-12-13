import { parseISO } from 'date-fns'
import { CalendarIcon, XIcon } from 'lucide-react'
import { useState } from 'react'
import type { Timestamp } from '@/api/client'
import { Button } from '@/components/ui/button'
import { Calendar } from '@/components/ui/calendar'
import { Popover, PopoverContent, PopoverTrigger } from '@/components/ui/popover'
import { describeTimestamp, withDate } from '@/lib/org'

export function DateField({
  id,
  value,
  onChange,
}: {
  id: string
  value: Timestamp | null
  onChange: (value: Timestamp | null) => void
}) {
  const [open, setOpen] = useState(false)
  return (
    <div className="flex gap-1">
      <Popover open={open} onOpenChange={setOpen}>
        <PopoverTrigger asChild>
          <Button id={id} variant="outline" className="flex-1 justify-start font-normal">
            <CalendarIcon />
            {value ? describeTimestamp(value) : <span className="text-muted-foreground">None</span>}
          </Button>
        </PopoverTrigger>
        <PopoverContent className="w-auto p-0" align="start">
          <Calendar
            mode="single"
            weekStartsOn={1}
            selected={value ? parseISO(value.date) : undefined}
            defaultMonth={value ? parseISO(value.date) : undefined}
            onSelect={(date) => {
              if (date) {
                onChange(withDate(value, date))
                setOpen(false)
              }
            }}
          />
        </PopoverContent>
      </Popover>
      {value && (
        <Button variant="ghost" size="icon" aria-label="Clear date" onClick={() => onChange(null)}>
          <XIcon />
        </Button>
      )}
    </div>
  )
}

