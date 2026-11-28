import { useState } from "react";
import { Calendar, ChevronDown, ChevronRight } from "lucide-react";
import type { CalendarEvent } from "../types";

interface CalendarDrawerProps {
  events: CalendarEvent[];
}

export function CalendarDrawer({ events }: CalendarDrawerProps) {
  const [isOpen, setIsOpen] = useState(false);

  const countLabel =
    events.length === 0 ? "Kosong" : `${events.length} agenda`;

  return (
    <section
      aria-label="Jadwal kalender hari ini"
      className="border-t border-white/[0.1] pt-2"
    >
      <button
        type="button"
        onClick={() => setIsOpen((prev) => !prev)}
        aria-expanded={isOpen}
        className="flex w-full items-center justify-between gap-2 rounded-md border border-white/[0.12] bg-white/[0.05] px-2.5 py-1.5 text-left text-xs transition-colors hover:border-[#4EA8DE]/80 hover:bg-white/[0.1] active:bg-white/[0.14]"
      >
        <span className="flex items-center gap-1.5 font-medium text-[#E6EDF3]">
          {isOpen ? (
            <ChevronDown
              size={14}
              aria-hidden="true"
              className="shrink-0 text-[#B1BAC4]"
            />
          ) : (
            <ChevronRight
              size={14}
              aria-hidden="true"
              className="shrink-0 text-[#B1BAC4]"
            />
          )}
          <Calendar
            size={13}
            aria-hidden="true"
            className="shrink-0 text-[#B1BAC4]"
          />
          <span>Jadwal hari ini</span>
        </span>
        <span className="tabular-nums text-[#B1BAC4]">{countLabel}</span>
      </button>

      {isOpen && (
        <div className="mt-2 max-h-40 overflow-y-auto pr-0.5">
          {events.length === 0 ? (
            <p className="px-1 py-1.5 text-xs text-[#B1BAC4]">
              Tidak ada jadwal di kalender hari ini.
            </p>
          ) : (
            <ul className="space-y-1.5">
              {events.map((event) => (
                <li
                  key={event.id}
                  className="flex items-baseline gap-2.5 rounded-md border border-white/[0.08] bg-white/[0.05] px-2.5 py-1.5 text-xs"
                >
                  <span className="w-[78px] shrink-0 tabular-nums text-[#B1BAC4]">
                    {event.allDay
                      ? "Sepanjang hari"
                      : `${event.startTime} - ${event.endTime}`}
                  </span>
                  <span className="min-w-0 flex-1 text-[#E6EDF3]">
                    {event.title}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </section>
  );
}
