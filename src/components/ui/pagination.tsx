import * as React from "react";
import { MoreHorizontal } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { cn } from "@/lib/utils";

interface PaginationProps {
  /**
   * Current page number (1-indexed)
   */
  currentPage: number;
  /**
   * Total number of pages
   */
  totalPages: number;
  /**
   * Page size (items per page)
   */
  pageSize?: number;
  /**
   * Total number of items
   */
  totalCount?: number;
  /**
   * Callback when page changes
   */
  onPageChange: (page: number) => void;
  /**
   * Callback when page size changes
   */
  onPageSizeChange?: (pageSize: number) => void;
  /**
   * Available page size options
   */
  pageSizeOptions?: number[];
  /**
   * Whether to show page size selector
   */
  showSizeChanger?: boolean;
  /**
   * Optional className for styling
   */
  className?: string;
}

/**
 * Advanced Pagination component for navigating through paginated content
 * 
 * @example
 * <Pagination
 *   currentPage={1}
 *   totalPages={5}
 *   pageSize={10}
 *   totalCount={50}
 *   onPageChange={(page) => setCurrentPage(page)}
 *   onPageSizeChange={(size) => setPageSize(size)}
 * />
 */
export const Pagination: React.FC<PaginationProps> = ({
  currentPage,
  totalPages,
  pageSize = 10,
  totalCount = 0,
  onPageChange,
  onPageSizeChange,
  pageSizeOptions = [10, 30, 50, 100],
  showSizeChanger = true,
  className,
}) => {
  if (totalPages <= 1 && !showSizeChanger) {
    return null;
  }

  // 生成页码数组
  const getPageNumbers = () => {
    const pages: (number | 'ellipsis')[] = [];
    const showEllipsis = totalPages > 7;

    if (!showEllipsis) {
      // 如果总页数不多，显示所有页码
      for (let i = 1; i <= totalPages; i++) {
        pages.push(i);
      }
    } else {
      // 复杂的省略号逻辑
      pages.push(1);
      
      if (currentPage > 4) {
        pages.push('ellipsis');
      }
      
      const start = Math.max(2, currentPage - 1);
      const end = Math.min(totalPages - 1, currentPage + 1);
      
      for (let i = start; i <= end; i++) {
        if (!pages.includes(i)) {
          pages.push(i);
        }
      }
      
      if (currentPage < totalPages - 3) {
        pages.push('ellipsis');
      }
      
      if (totalPages > 1) {
        pages.push(totalPages);
      }
    }

    return pages;
  };

  const pageNumbers = getPageNumbers();

  const startItem = (currentPage - 1) * pageSize + 1;
  const endItem = Math.min(currentPage * pageSize, totalCount);

  return (
    <div className={cn("flex items-center justify-between px-2 py-4", className)}>
      <div className="flex items-center gap-6 text-sm text-muted-foreground">
        <div>
          显示 {startItem}-{endItem} 条，共 {totalCount} 条
        </div>
        
        {showSizeChanger && onPageSizeChange && (
          <div className="flex items-center gap-2">
            <span>每页</span>
            <Select
              value={pageSize.toString()}
              onValueChange={(value) => onPageSizeChange(parseInt(value))}
            >
              <SelectTrigger className="w-[70px] h-8">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                {pageSizeOptions.map(size => (
                  <SelectItem key={size} value={size.toString()}>
                    {size}
                  </SelectItem>
                ))}
              </SelectContent>
            </Select>
            <span>条</span>
          </div>
        )}
      </div>

      {totalPages > 1 && (
        <div className="flex items-center gap-2">
          <div className="flex items-center gap-1">
            {pageNumbers.map((page, index) => (
              page === 'ellipsis' ? (
                <div key={`ellipsis-${index}`} className="flex items-center justify-center w-8 h-8">
                  <MoreHorizontal className="h-4 w-4 text-muted-foreground" />
                </div>
              ) : (
                <Button
                  key={page}
                  variant={currentPage === page ? "default" : "outline"}
                  size="sm"
                  onClick={() => {
                    onPageChange(page);
                    // 滚动到顶部
                    window.scrollTo({ top: 0, behavior: 'smooth' });
                  }}
                  className="h-8 w-8 p-0"
                >
                  {page}
                </Button>
              )
            ))}
          </div>
        </div>
      )}
    </div>
  );
}; 